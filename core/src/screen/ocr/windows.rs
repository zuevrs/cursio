//! No WinRT Media_Ocr binding is enabled. Never report a successful empty
//! recognition or send the picture to a different recognizer.
use super::TextHit;

pub(super) fn recognize(_: &[u8], _: u64) -> Result<Vec<TextHit>, String> {
    Err("Windows OCR unavailable in this build (Media_Ocr disabled)".into())
}

impl TextHit {
    /// Convert a Windows pixel box into the same top-left fractions as Vision.
    /// The caller must supply the dimensions of the raster that was recognized.
    pub fn from_pixel_box(text: String, [x, y, width, height]: [f64; 4], (w, h): (u32, u32), confidence: f32) -> Option<Self> {
        let (w, h) = (f64::from(w), f64::from(h));
        let hit = Self { text, x: x / w, y: y / h, width: width / w, height: height / h, confidence };
        hit.center()?;
        Some(hit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unavailable_is_distinct_from_no_matches() {
        assert!(recognize(&[], 400).is_err());
        let hit = |size| TextHit::from_pixel_box("Open".into(), [20., 10., 40., 20.], size, 0.9);
        assert_eq!(hit((160, 40)).unwrap().center(), Some((0.25, 0.5)));
        assert!(hit((0, 40)).is_none());
        assert!(hit((160, 20)).is_none());
    }
}
