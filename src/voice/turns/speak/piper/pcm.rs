//! Preserve sample boundaries across socket reads. Drop only the initial digital
//! silence. Once speech starts, pauses are part of the selected voice's timing.
#[derive(Default)]
pub(super) struct Frames {
    low: Option<u8>,
    started: bool,
}

impl Frames {
    pub(super) fn started(&self) -> bool {
        self.started
    }

    pub(super) fn prefix(&self, buffer: &mut [u8]) -> usize {
        if let Some(low) = self.low {
            buffer[0] = low;
            1
        } else {
            0
        }
    }

    pub(super) fn push(&mut self, bytes: &[u8], emit: impl FnOnce(&[u8]) -> bool) -> bool {
        let mut pairs = bytes.chunks_exact(2);
        self.low = pairs.remainder().first().copied();
        let start = if self.started {
            0
        } else {
            let Some(index) = pairs.position(|pair| pair != [0, 0]) else { return true };
            self.started = true;
            index * 2
        };
        let end = bytes.len() & !1;
        start == end || emit(&bytes[start..end])
    }

    pub(super) fn complete(&self) -> bool {
        self.started && self.low.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_pcm_starts_on_the_first_complete_signal_and_preserves_internal_pauses() {
        let pcm = [0, 0, 0, 0, 0, 1, 0, 0, 255, 127];
        for split in 0..=pcm.len() {
            let mut frames = Frames::default();
            let mut received = Vec::new();
            for part in [&pcm[..split], &pcm[split..]] {
                let mut buffer = [0; 16];
                let offset = frames.prefix(&mut buffer);
                buffer[offset..offset + part.len()].copy_from_slice(part);
                assert!(frames.push(&buffer[..offset + part.len()], |chunk| {
                    assert_eq!(chunk.len() % 2, 0);
                    received.extend_from_slice(chunk);
                    true
                }));
            }
            assert_eq!(received, pcm[4..]);
            assert!(frames.complete());
        }
    }

    #[test]
    fn silence_truncation_and_receiver_loss_do_not_finish_a_reply() {
        let mut frames = Frames::default();
        assert!(frames.push(&[0; 1024], |_| panic!()));
        assert!(!frames.complete());
        assert!(frames.push(&[1, 2, 3], |_| true));
        assert!(!frames.complete());
        assert!(!frames.push(&[3, 4, 5, 6], |_| false));
    }
}
