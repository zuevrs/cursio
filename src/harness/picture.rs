//! Where a picture of the window goes and which part of it is kept (`render`, `shot`, `shotr`).

/// The name a picture is written under. On Windows the scale is in the name (`start.png` is written as `start@1.25x.png`): a PC draws its
/// windows at 100, 125, 150 per cent and more, so the pixels of a picture are the window's points times a number that the picture alone does not tell,
/// and a file kept without it is looked at as if it were another. A name that already ends in a scale is left as it is. The pictures of a Mac are
/// written where the script said.
#[cfg(any(feature = "offscreen", test))]
pub fn picture_path(path: &str, scale: f32) -> String {
    if cfg!(windows) { name_with_scale(path, scale) } else { path.to_string() }
}

/// `path` with `@<scale>x` before its extension (at its end when it has none): `a\b.png` at 1.25 is `a\b@1.25x.png`, a whole number is
/// written as one (`@2x`).
#[cfg(any(feature = "offscreen", test))]
pub fn name_with_scale(path: &str, scale: f32) -> String {
    let name_from = path.rfind(['/', '\\']).map_or(0, |at| at + 1);
    let (folder, name) = path.split_at(name_from);
    let (stem, extension) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    if ends_in_a_scale(stem) {
        return path.to_string();
    }
    format!("{folder}{stem}@{scale}x{extension}")
}

/// Whether a name already says its scale: `shot@2x`, `start@1.25x`.
#[cfg(any(feature = "offscreen", test))]
fn ends_in_a_scale(stem: &str) -> bool {
    let Some((_, tail)) = stem.rsplit_once('@') else {
        return false;
    };
    let Some(number) = tail.strip_suffix('x') else {
        return false;
    };
    !number.is_empty() && number.chars().all(|c| c.is_ascii_digit() || c == '.') && number.parse::<f32>().is_ok()
}

/// The part of a picture of `width` by `height` pixels that a rectangle of points is: `[x, y, w, h]` times the scale, kept inside the picture
/// (left, top, width, height in pixels). None when the rectangle has no size or none of it is inside.
#[cfg(any(feature = "offscreen", test))]
pub fn region_pixels(region: [f32; 4], scale: f32, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
    let [x, y, across, down] = region.map(|value| value * scale);
    if ![x, y, across, down].iter().all(|value| value.is_finite()) || across <= 0.0 || down <= 0.0 {
        return None;
    }
    let (left, top) = (x.max(0.0).round(), y.max(0.0).round());
    let (right, bottom) = ((x + across).min(width as f32).round(), (y + down).min(height as f32).round());
    (right > left && bottom > top).then_some((left as u32, top as u32, (right - left) as u32, (bottom - top) as u32))
}
