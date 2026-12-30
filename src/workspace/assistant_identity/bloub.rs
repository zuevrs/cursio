//! The only keys that may select an embedded Bloub picture. State belongs to the
//! view, never to the saved preference. Each slot contains one static PNG.
static PACK: &[u8] = include_bytes!("../../../assets/bloub/posters.pack");
const LICENSE: &[u8] = include_bytes!("../../../assets/bloub/LICENSE");
pub(super) const FINISHES: usize = 4;
pub(super) const SHAPES: usize = 14;
const STATES: [&str; 6] = ["idle", "listen", "think", "work", "speak", "sleep"];
const COUNT: usize = FINISHES * SHAPES;
const RECORD: usize = 32 + STATES.len() * 8;
const FIRST: usize = 9 + LICENSE.len();

// The existing Face::Glyph slot carries a static string. Only the first column
// is a disk key. The other columns let callers convey a state without allocating.
macro_rules! slots {
    ($finish:literal, $shape:literal) => {
        [concat!("bloub:", $finish, ":", $shape),
         concat!("bloub:", $finish, ":", $shape, ":listen"),
         concat!("bloub:", $finish, ":", $shape, ":think"),
         concat!("bloub:", $finish, ":", $shape, ":work"),
         concat!("bloub:", $finish, ":", $shape, ":speak"),
         concat!("bloub:", $finish, ":", $shape, ":sleep")]
    };
}

macro_rules! catalog {
    ($($shape:literal),*) => {
        static KEYS: [[&str; STATES.len()]; COUNT] = [
            $(slots!("flat", $shape),)* $(slots!("plush", $shape),)*
            $(slots!("sticker", $shape),)* $(slots!("matrix", $shape),)*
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
pub(super) struct Preset(usize);

impl Preset {
    pub(super) fn at(finish: usize, shape: usize) -> Self {
        Self(finish * SHAPES + shape)
    }

    pub(super) fn finish(self) -> usize { self.0 / SHAPES }
    pub(super) fn shape(self) -> usize { self.0 % SHAPES }
    pub(super) fn label(self) -> &'static str {
        static NAMES: std::sync::LazyLock<[String; SHAPES]> = std::sync::LazyLock::new(|| {
            std::array::from_fn(|i| catalog_name(Preset::at(0, i).key(), 2))
        });
        &NAMES[self.shape()]
    }

    pub(super) fn key(self) -> &'static str { KEYS[self.0][0] }

    pub(super) fn read(key: &str) -> Option<Self> {
        KEYS.iter().position(|row| row[0] == key).map(Self)
    }

    pub(super) fn in_state(self, state: &str) -> &'static str {
        KEYS[self.0][STATES.iter().position(|&id| id == state).unwrap_or(0)]
    }

    /// Start with the four signature pictures. Visit every silhouette before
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

pub(super) fn poster(slot: &str) -> Option<&'static [u8]> {
    let (key, state) = slot.rsplit_once(':')?;
    let (preset, index) = match STATES.iter().position(|&id| id == state) {
        Some(i) if i > 0 => (Preset::read(key)?, i),
        _ => (Preset::read(slot)?, 0),
    };
    frame(PACK, preset, index)
}

fn frame(data: &[u8], preset: Preset, state: usize) -> Option<&[u8]> {
    let magic = [b'B', b'L', b'O', b'U', b'B', 1];
    if data.get(..6)? != magic || *data.get(6)? as usize != COUNT || state >= STATES.len() || preset.0 >= COUNT
        || u16::from_le_bytes(data.get(7..9)?.try_into().ok()?) as usize != LICENSE.len() {
        return None;
    }
    let base = FIRST + preset.0 * RECORD;
    let key = data.get(base..base + 32)?.split(|&b| b == 0).next()?;
    if key != preset.key().as_bytes() { return None }
    let at = base + 32 + state * 8;
    let word = |n| Some(u32::from_le_bytes(data.get(n..n + 4)?.try_into().ok()?) as usize);
    let offset = word(at)?;
    let len = word(at + 4)?;
    if offset < FIRST + COUNT * RECORD || len > 128 * 128 * 5 { return None }
    let png = data.get(offset..offset.checked_add(len)?)?;
    // PNG signature, IHDR, 128 x 128, 8-bit RGBA.
    (png.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x80\0\0\0\x80\x08\x06")
        && png.ends_with(b"\0\0\0\0IEND\xaeB\x60\x82")).then_some(png)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complete_pack_has_one_bounded_picture_per_slot_and_the_license() {
        assert_eq!(&PACK[9..FIRST], LICENSE);
        let mut next = FIRST + COUNT * RECORD;
        for i in 0..COUNT {
            let preset = Preset(i);
            assert_eq!(Preset::read(preset.key()), Some(preset));
            let name = format!("bloub:{}:{}", finish_name(preset.finish()), preset.label());
            assert_eq!(name.to_ascii_lowercase(), preset.key());
            for state in STATES {
                let png = poster(preset.in_state(state)).unwrap();
                assert_eq!(png.as_ptr(), PACK[next..].as_ptr());
                next += png.len();
            }
        }
        assert_eq!(next, PACK.len());
    }

    #[test]
    fn bad_offsets_lengths_keys_and_truncation_are_refused() {
        let mut bytes = PACK[..FIRST + COUNT * RECORD].to_vec();
        let first = Preset(0);
        for end in [0, 8, FIRST, FIRST + 40, bytes.len()] {
            assert!(frame(&bytes[..end], first, 0).is_none());
        }
        assert!(frame(PACK, first, STATES.len()).is_none());
        assert!(frame(PACK, Preset(COUNT), 0).is_none());
        for at in [0, FIRST, FIRST + 32, FIRST + 36] {
            bytes.copy_from_slice(&PACK[..FIRST + COUNT * RECORD]);
            bytes[at..at + 4].fill(255);
            assert!(frame(&bytes, first, 0).is_none());
        }
        assert!(poster("bloub:flat:cloud:spin").is_none());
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
