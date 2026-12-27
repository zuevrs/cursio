// The shared decoder also accepts whitespace and URL-safe symbols. Check
// full groups in place. Only the final quartet can have unused bits or padding.
pub(super) fn decode(encoded: &str) -> Option<Vec<u8>> {
    if encoded.is_empty() || encoded.len() % 4 != 0 { return None }
    let (body, tail) = encoded.split_at_checked(encoded.len() - 4)?;
    if !body.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/')) {
        return None;
    }
    let bytes = crate::browser::unbase64(encoded)?;
    let offset = body.len() / 4 * 3;
    (crate::mcp::base64(bytes.get(offset..)?) == tail).then_some(bytes)
}

// A transport fragment can split a little-endian sample. Never take the
// microphone floor until there is at least one playable frame.
#[derive(Default)]
pub(super) struct Frames {
    low: Option<u8>,
}

impl Frames {
    pub(super) fn accept(&mut self, mut bytes: Vec<u8>) -> Option<Vec<u8>> {
        if let Some(low) = self.low.take() {
            bytes.insert(0, low);
        }
        if bytes.len() % 2 != 0 {
            self.low = bytes.pop();
        }
        (!bytes.is_empty()).then_some(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strict_audio_encoding_matches_the_full_round_trip() {
        for n in 1..=18 {
            let data: Vec<u8> = (0..n).map(|i| (i * 197 + 251) as u8).collect();
            let encoded = crate::mcp::base64(&data);
            assert_eq!(decode(&encoded), Some(data));
            for index in 0..encoded.len() {
                for replacement in [b'=', b' ', b'\n', b'_', b'-', b'/', b'+', b'A', b'B'] {
                    let mut changed = encoded.clone().into_bytes();
                    changed[index] = replacement;
                    let candidate = String::from_utf8(changed).unwrap();
                    let expected = crate::browser::unbase64(&candidate)
                        .filter(|bytes| !bytes.is_empty() && crate::mcp::base64(bytes) == candidate);
                    assert_eq!(decode(&candidate), expected);
                }
            }
        }
        for invalid in ["", "AAAAA", "AAAéAAA", "AA==AAAA", "AB=="] {
            assert!(decode(invalid).is_none());
        }
    }

    #[test]
    fn fragmentation_preserves_samples_and_cancellation_discards_the_tail() {
        let recording: Vec<u8> = (0..=255).collect();
        for width in 1..=recording.len() {
            let mut frames = Frames::default();
            let mut played = Vec::new();
            for block in recording.chunks(width) {
                if let Some(data) = frames.accept(block.to_vec()) {
                    assert!(!data.is_empty() && data.len() % 2 == 0);
                    played.extend(data);
                }
            }
            assert_eq!(played, recording);
        }
        let mut interrupted = Frames::default();
        assert_eq!(interrupted.accept(vec![129]), None);
        let mut next = Frames::default();
        assert_eq!(next.accept(vec![13, 41]), Some(vec![13, 41]));
        assert_eq!(interrupted.accept(vec![3]), Some(vec![129, 3]));
    }
}
