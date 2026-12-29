use super::TextHit;

// The Windows bindings in this build do not include Media_Ocr.
pub(super) fn recognize(_: &[u8], _: u64) -> Result<Vec<TextHit>, String> {
    Err("Windows OCR feature unavailable".into())
}
