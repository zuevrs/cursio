//! The weight that a label meant to be Medium is asked for.
//!
//! Medium is the number 500, and on a Mac a label asked for 500 is drawn in Regular. The text system's font library reads the system font's Medium face
//! as 530 (CoreText calls it 0.23 and the library's table turns that into 530), so no face reads 500, and the rule that picks a face for a number from
//! 450 to 500 then takes the Regular one first. A number above 500 and up to 530 reaches the Medium face. A family that has no Medium face answers the
//! same number with the face above it, the Bold or the Semibold, which is worse than Regular, so the number to ask for is the family's to tell: it is
//! found by asking the text system which face it would draw (never by a list of families), and a family without a Medium face keeps the usual 500.
//! Windows draws 500 as the true Medium and keeps the usual number whatever the family is.

use gpui_kit::{FontId, FontWeight, SharedString, TextSystem};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex};

/// The usual number of Medium, and the one a family without a Medium face is asked for (Regular is what it has).
pub(super) const USUAL: u32 = 500;

/// The number that reaches the Medium face of a family on a Mac: above the 500 that the font library sends to Regular, and not above the 530 it reads
/// Medium as (531 and up reaches Semibold).
pub(super) const REACHING: u32 = 520;

/// The numbers of a Regular and of a Semibold face, which a request is told apart from.
const REGULAR: u32 = 400;
const SEMIBOLD: u32 = 600;

/// What the family of the window is asked for. The system's own family, which a window has until one is named, has a Medium face, so a Mac starts with the
/// number that reaches it; naming another family settles this again (`theme::set_window_font`).
static WINDOW: AtomicU32 = AtomicU32::new(if cfg!(target_os = "macos") { REACHING } else { USUAL });

/// What each family that was asked about is asked for, so that the text system is asked once for a family.
static KNOWN: LazyLock<Mutex<HashMap<SharedString, u32>>> = LazyLock::new(Mutex::default);

/// The weight of a label that is meant to be Medium, in the family of the window: every such label is asked for this and for nothing else, so that it
/// is drawn in the Medium face on a Mac and in the usual 500 on Windows, and so that a width that is measured is the width that is drawn.
pub fn medium() -> FontWeight {
    FontWeight(WINDOW.load(Ordering::Relaxed) as f32)
}

/// The same in a family of its own, such as the font of code, which is the person's to name and may have no Medium face.
pub fn medium_in(family: &SharedString, system: &TextSystem) -> FontWeight {
    FontWeight(asked_in(family, system) as f32)
}

/// What a terminal font is asked for when its weight is the number `number` (`font.weight`, 300, 400 or 500 for its three words): the 500 that is Medium is
/// the number that reaches the Medium face of `family`, as it is for a label, and any other number is asked as it stands.
pub fn terminal(number: u16, family: &SharedString, system: &TextSystem) -> FontWeight {
    if u32::from(number) == USUAL { medium_in(family, system) } else { FontWeight(f32::from(number)) }
}

/// Looks at the family that the window is drawn in and keeps what it is asked for. Called when a family is named.
pub(super) fn settle(family: &SharedString, system: &TextSystem) {
    WINDOW.store(asked_in(family, system), Ordering::Relaxed);
}

fn asked_in(family: &SharedString, system: &TextSystem) -> u32 {
    if !cfg!(target_os = "macos") {
        return USUAL;
    }
    let mut known = KNOWN.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    *known.entry(family.clone()).or_insert_with(|| {
        let face = |number: u32| {
            let mut wanted = gpui_kit::font(family.clone());
            wanted.weight = FontWeight(number as f32);
            system.resolve_font(&wanted)
        };
        number_for(face(REGULAR), face(REACHING), face(SEMIBOLD))
    })
}

/// The number to ask for, from the faces that a Regular, a just-above-500 and a Semibold request were answered with: the one above 500 is a Medium face
/// when it is neither of the other two, since a family that has none answers it with the face above, which is the Semibold when there is one and the Bold
/// when there is not.
pub(super) fn number_for(regular: FontId, reaching: FontId, semibold: FontId) -> u32 {
    if reaching != regular && reaching != semibold { REACHING } else { USUAL }
}
