//! Preserve sample boundaries across socket reads. Drop only the initial digital
//! silence. Once speech starts, pauses are part of the selected voice's timing.
#[derive(Default)]
pub(super) struct Frames {
    // Hold the first four bytes for format detection, then only odd trailing bytes.
    pending: [u8; 3],
    count: usize,
    checked: bool,
    started: bool,
}

impl Frames {
    pub(super) fn started(&self) -> bool {
        self.started
    }

    pub(super) fn prefix(&self, buffer: &mut [u8]) -> usize {
        buffer[..self.count].copy_from_slice(&self.pending[..self.count]);
        self.count
    }

    pub(super) fn push(&mut self, bytes: &[u8], emit: impl FnOnce(&[u8]) -> bool) -> bool {
        if !self.checked {
            if bytes.len() < 4 {
                self.pending[..bytes.len()].copy_from_slice(bytes);
                self.count = bytes.len();
                return true;
            }
            if super::super::service::container(bytes) { return false; }
            self.checked = true;
        }
        let mut pairs = bytes.chunks_exact(2);
        let tail = pairs.remainder();
        self.pending[..tail.len()].copy_from_slice(tail);
        self.count = tail.len();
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
        self.started && self.count == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_split_container_header_is_rejected_before_any_sample_is_emitted() {
        for signal in [b"RF64".as_slice(), b"fLaC", b"OggS", b"RIFF", b"ID3\x04"] {
            for split in 1..signal.len() {
                let mut frames = Frames::default();
                let mut buffer = [0; 8];
                assert!(frames.push(&signal[..split], |_| panic!()));
                let offset = frames.prefix(&mut buffer);
                buffer[offset..signal.len()].copy_from_slice(&signal[split..]);
                assert!(!frames.push(&buffer[..signal.len()], |_| panic!()));
                assert!(!frames.started() && !frames.complete());
            }
        }
    }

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
