//! The only keys that may select an embedded Bloub picture. State belongs to the
//! view, never to the saved preference. Timelines are shared by all finishes.
static PACK: &[u8] = include_bytes!("../../../assets/bloub/posters.pack");
const LICENSE: &[u8] = include_bytes!("../../../assets/bloub/LICENSE");
// Only the first four finishes have their own records. Mono uses Flat's artwork.
pub(super) const MONO: usize = 4;
pub(super) const FINISHES: usize = MONO + 1;
pub(super) const SHAPES: usize = 14;
const COUNT: usize = FINISHES * SHAPES;
const PACKED: usize = MONO * SHAPES;
const TIMELINES: usize = 9 + LICENSE.len();
const FIRST: usize = TIMELINES + 6 * 64;
const FRAMES: usize = 41;
const RECORD: usize = 36 + FRAMES * 8;

// The order is the one in Bloub's state catalog and the exporter.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum BloubState { Idle, Listen, Think, Work, Speak, Sleep }

impl BloubState {
    /// Return the pose and milliseconds to its next change. A still render
    /// uses the clip's own poster, even for clips that start in another pose.
    pub(crate) fn sample(self, elapsed: Option<u64>) -> (usize, Option<u64>) {
        let start = TIMELINES + self as usize * 64;
        let clip = &PACK[start..start + 64];
        let first = clip[0] as usize;
        if let Some(ms) = elapsed {
            let end = |at| u16::from_le_bytes([clip[at], clip[at + 1]]) as u64;
            let steps = clip[2] as usize;
            if (1..=20).contains(&steps) {
                let phase = ms % end(4 + (steps - 1) * 3).max(1);
                for i in 0..steps {
                    let at = 4 + i * 3;
                    let frame = clip[at + 2];
                    if phase < end(at) && frame < clip[1] {
                        // The final hold often continues across the seam.
                        let extra = if i + 1 == steps && clip[6] == frame { end(4) } else { 0 };
                        return (first + frame as usize, Some(end(at) - phase + extra));
                    }
                }
            }
        }
        (first, None)
    }
}

/// Keep each bot's phase stable across sorting, renaming and changing its picture.
pub(crate) fn stagger(id: &str) -> u64 {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    id.hash(&mut hash);
    hash.finish() % 7600
}

macro_rules! catalog {
    ($($shape:literal),*) => {
        static KEYS: [&str; COUNT] = [
            $(concat!("bloub:flat:", $shape),)* $(concat!("bloub:plush:", $shape),)*
            $(concat!("bloub:sticker:", $shape),)* $(concat!("bloub:matrix:", $shape),)*
            $(concat!("bloub:mono:", $shape),)*
        ];
    };
}

catalog!("circle", "triangle", "diamond", "squircle", "capsule", "hexagon", "pebble",
    "cloud", "droplet", "ghost", "spark", "pentagon", "octopus", "flower");

// The Bloub gallery names are its ASCII preset IDs with an initial capital.
fn catalog_name(key: &str, part: usize) -> String {
    let mut name = key.split(':').nth(part).unwrap_or_default().to_owned();
    name[..1].make_ascii_uppercase();
    name
}

pub(super) fn finish_name(index: usize) -> &'static str {
    static NAMES: std::sync::LazyLock<[String; FINISHES]> = std::sync::LazyLock::new(|| {
        std::array::from_fn(|i| catalog_name(Preset::at(i, 0).key(), 1))
    });
    &NAMES[index]
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Preset(usize);

impl Preset {
    pub(super) fn at(finish: usize, shape: usize) -> Self {
        Self(finish * SHAPES + shape)
    }

    pub(super) fn finish(self) -> usize { self.0 / SHAPES }
    pub(crate) fn is_mono(self) -> bool { self.finish() == MONO }
    fn artwork(self) -> Self {
        if self.is_mono() { Self::at(0, self.shape()) } else { self }
    }
    pub(crate) fn is_matrix(self) -> bool { self.finish() == 3 }
    pub(crate) fn is_sticker(self) -> bool { self.finish() == 2 }
    pub(super) fn shape(self) -> usize { self.0 % SHAPES }
    pub(super) fn label(self) -> &'static str {
        static NAMES: std::sync::LazyLock<[String; SHAPES]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| catalog_name(Preset::at(0, i).key(), 2))
        });
        &NAMES[self.shape()]
    }

    pub(super) fn key(self) -> &'static str { KEYS[self.0] }

    pub(crate) fn read(key: &str) -> Option<Self> {
        KEYS.iter().position(|&id| id == key).map(Self)
    }

    pub(crate) fn accent(self) -> u32 {
        let at = FIRST + self.artwork().0 * RECORD + 32;
        u32::from_be_bytes([0, PACK[at], PACK[at + 1], PACK[at + 2]])
    }

    pub(crate) fn png(self, index: usize) -> Option<&'static [u8]> {
        frame(PACK, self, index)
    }

    /// Visit every silhouette before
    /// repeating any, rotating the finish each time through the shapes.
    pub(super) fn unused(taken: impl IntoIterator<Item = Self>) -> Option<Self> {
        let mut used = [false; COUNT];
        for preset in taken { used[preset.0] = true; }
        let order = [7, 12, 9, 3, 10, 13, 8, 5, 4, 6, 2, 1, 0, 11];
        (0..COUNT).map(|i| {
            let at = i % SHAPES;
            Self::at((at + i / SHAPES) % FINISHES, order[at])
        }).find(|preset| !used[preset.0])
    }
}

fn frame(data: &[u8], preset: Preset, index: usize) -> Option<&[u8]> {
    let magic = [b'B', b'L', b'O', b'U', b'B', 2];
    if data.get(..6)? != magic || *data.get(6)? as usize != PACKED || index >= FRAMES || preset.0 >= COUNT
        || u16::from_le_bytes(data.get(7..9)?.try_into().ok()?) as usize != LICENSE.len() {
        return None;
    }
    let preset = preset.artwork();
    let base = FIRST + preset.0 * RECORD;
    let key = data.get(base..base + 32)?.split(|&b| b == 0).next()?;
    if key != preset.key().as_bytes() { return None }
    let at = base + 36 + index * 8;
    let word = |n| Some(u32::from_le_bytes(data.get(n..n + 4)?.try_into().ok()?) as usize);
    let offset = word(at)?;
    let len = word(at + 4)?;
    if offset < FIRST + PACKED * RECORD || len > 80 * 80 * 5 { return None }
    let png = data.get(offset..offset.checked_add(len)?)?;
    // PNG signature, IHDR, 80 x 80, 8-bit RGBA.
    (png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x50\0\0\0\x50\x08\x06")
        && png.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82")).then_some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_pack_has_one_bounded_picture_per_slot_and_the_license() {
        assert_eq!(&PACK[9..TIMELINES], LICENSE);
        // Generated finishes share records and do not extend the packed image data.
        let mut next = FIRST + PACKED * RECORD;
        for i in 0..PACKED {
            let preset = Preset(i);
            assert_eq!(Preset::read(preset.key()), Some(preset));
            let name = format!("bloub:{}:{}", finish_name(preset.finish()), preset.label());
            assert_eq!(name.to_ascii_lowercase(), preset.key());
            for index in 0..FRAMES {
                let png = preset.png(index).unwrap();
                assert_eq!(png.as_ptr(), PACK[next..].as_ptr());
                next += png.len();
            }
        }
        assert_eq!(next, PACK.len());
    }

    #[test]
    fn mono_round_trips_and_reuses_every_flat_frame_and_swatch() {
        assert_eq!((FINISHES, COUNT), (5, 70));
        assert_eq!(Preset::read("bloub:mono:ghost"), Some(Preset::at(4, 9)));
        for shape in 0..SHAPES {
            let mono = Preset::at(MONO, shape);
            let flat = Preset::at(0, shape);
            assert_eq!(Preset::read(mono.key()), Some(mono));
            assert_eq!(format!("bloub:{}:{}", finish_name(MONO), mono.label()).to_ascii_lowercase(), mono.key());
            assert_eq!(mono.accent(), flat.accent());
            for index in 0..FRAMES {
                assert!(std::ptr::eq(mono.png(index).unwrap(), flat.png(index).unwrap()));
            }
        }
    }

    #[test]
    fn every_bloub_pose_keeps_its_mask_and_expression_in_both_looks() {
        use crate::widgets::tint_bloub;
        // Test actual relative luminance in linear light, including the darkest poses.
        let linear: [f32; 256] = std::array::from_fn(|i| {
            let channel = i as f32 / 255.0;
            if channel <= 0.04045 { channel / 12.92 } else { ((channel + 0.055) / 1.055).powf(2.4) }
        });
        let luminance = |[r, g, b, _]: [u8; 4]| {
            0.2126 * linear[r as usize] + 0.7152 * linear[g as usize] + 0.0722 * linear[b as usize]
        };
        let chroma = |[r, g, b, _]: [u8; 4]| (r.max(g).max(b) - r.min(g).min(b)) as u32;
        for i in 0..COUNT {
            let preset = Preset(i);
            for index in 0..FRAMES {
                let source = image::load_from_memory(preset.png(index).unwrap()).unwrap().into_rgba8();
                for dark in [false, true] {
                    let mut colour = source.clone();
                    let mut calm = source.clone();
                    tint_bloub(&mut colour, preset, false, dark);
                    tint_bloub(&mut calm, preset, true, dark);
                    // Mono stays monochrome with either global setting. Only dark Matrix lifts its original colours.
                    if preset.is_mono() {
                        assert_eq!(colour, calm);
                        assert!(colour.pixels().all(|p| chroma(p.0) == 0));
                    } else if !dark || !preset.is_matrix() {
                        assert_eq!(colour, source);
                    }
                    let (mut original, mut muted) = (0, 0);
                    let (mut eyes, mut body) = (0, 0);
                    let (mut light, mut quiet, mut glow) = (0.0, 0.0, 0.0);
                    for ((raw, full), plain) in source.pixels().zip(colour.pixels()).zip(calm.pixels()) {
                        let [r, g, b, a] = raw.0;
                        assert_eq!((full[3], plain[3]), (a, a));
                        if a == 0 { continue }
                        original += chroma(full.0);
                        muted += chroma(plain.0);
                        if a < 240 { continue }
                        let peak = r.max(g).max(b);
                        let eye = match preset.finish() {
                            2 => peak <= 60,
                            3 => peak >= 190,
                            _ => r.min(g).min(b) >= 245,
                        };
                        if eye {
                            eyes += 1;
                            if preset.is_matrix() {
                                assert_eq!(raw, full);
                                glow += luminance(full.0);
                            }
                            assert!(if dark { luminance(plain.0) > 0.8 } else { luminance(plain.0) < 0.04 });
                        } else if preset.is_matrix() && peak <= 60 {
                            light += luminance(full.0);
                            quiet += luminance(plain.0);
                            body += 1;
                        }
                    }
                    assert!(eyes > 0, "{preset:?} frame {index} has no eye samples");
                    assert!(muted * 4 <= original, "{preset:?} frame {index}: {muted} vs {original}");
                    if dark && preset.is_matrix() {
                        assert_ne!(colour, source, "the dark grid needs its contrast lift");
                        assert!(body > 0 && light.min(quiet) / body as f32 >= 0.22, "{preset:?} frame {index}");
                        assert!(glow / eyes as f32 > light / body as f32, "{preset:?} frame {index} lost its glow");
                    }
                }
            }
        }
    }

    #[test]
    fn bad_offsets_lengths_keys_and_truncation_are_refused() {
        let mut bytes = PACK[..FIRST + PACKED * RECORD].to_vec();
        let first = Preset(0);
        for end in [0, 8, FIRST, FIRST + 44, bytes.len()] {
            assert!(frame(&bytes[..end], first, 0).is_none());
        }
        assert!(frame(PACK, first, FRAMES).is_none());
        assert!(frame(PACK, Preset(COUNT), 0).is_none());
        for at in [0, FIRST, FIRST + 36, FIRST + 40] {
            bytes.copy_from_slice(&PACK[..FIRST + PACKED * RECORD]);
            bytes[at..at + 4].fill(255);
            assert!(frame(&bytes, first, 0).is_none());
        }
        assert!(Preset::read("bloub:flat:cloud:spin").is_none());
    }

    #[test]
    fn timers_visit_every_pose_once_or_more_and_stop_for_still_frames() {
        use BloubState::*;
        let mut start = 0;
        for (state, period, count) in [
            (Idle, 7600, 6), (Listen, 4800, 4), (Think, 5600, 9),
            (Work, 3200, 12), (Speak, 5200, 6), (Sleep, 4400, 4),
        ] {
            assert_eq!(state.sample(None), (start, None));
            let mut seen = std::collections::HashSet::new();
            let mut ms = 0;
            while ms < period {
                let (frame, wait) = state.sample(Some(ms));
                assert!((start..start + count).contains(&frame));
                seen.insert(frame);
                let wait = wait.unwrap();
                assert!(wait > 0);
                assert_eq!(state.sample(Some(ms + wait - 1)), (frame, Some(1)));
                ms += wait;
                assert_ne!(state.sample(Some(ms)).0, frame);
            }
            assert_eq!(state.sample(Some(period)), state.sample(Some(0)));
            assert_eq!(seen.len(), count);
            start += count;
        }
        assert_eq!(start, FRAMES);
    }

    #[test]
    fn blinks_land_on_the_two_idle_peaks_and_the_end_of_the_second_scan() {
        for (state, peak) in [(BloubState::Idle, 1860), (BloubState::Idle, 5930), (BloubState::Work, 2960)] {
            let pose = |ms| state.sample(Some(ms)).0;
            assert_ne!(pose(peak), pose(peak - 100));
            assert_ne!(pose(peak), pose(peak + 100));
        }
    }

    #[test]
    fn reordering_bots_preserves_their_independent_blink_clocks() {
        let first = stagger("assistant-1");
        let second = stagger("assistant-2");
        assert_ne!(first, second);
        assert_eq!([second, first], ["assistant-2", "assistant-1"].map(stagger));
    }

    #[test]
    fn defaults_cover_all_shapes_then_all_presets_without_duplicates() {
        let mut used = Vec::new();
        while let Some(preset) = Preset::unused(used.iter().copied()) {
            assert!(!used.contains(&preset));
            if used.len() < SHAPES { assert!(used.iter().all(|other| other.shape() != preset.shape())); }
            if used.len() < FINISHES { assert_eq!(preset.finish(), used.len()); }
            used.push(preset);
        }
        assert_eq!(used.len(), COUNT);
    }
}
