//! Key caps read in every scheme (`build155_thread_holds_from_tern`, C6; Tern 0.9.12 found its key hints too faint in two looks). The test of the
//! tone ladder (`schemes::tests`) holds text and icons on each rung, and `scheme_contrast` the pairs the window draws on its grounds and its lit
//! fills; a cap is a small tone of its own, one step lit on the tone it stands on, so the faintest words of the window stand on a fill that neither
//! of them knew. Each pair below is the recipe of the file that draws it, named in the pair, written again from the same lines where this folder
//! cannot call it (`chat_ui` is not reachable from here, as `contrast_tests` says of its own). They all read, and this keeps it so. The letter of a
//! row of an ask card did not, in nine dark looks: it is drawn from a function of the Thread, and `chat_ui/tests/ask_letter_ink.rs` holds it.

use super::*;
use crate::design::{self, Tone};

/// What the words of a cap are read at: 4.5 to 1 (WCAG 1.4.3 AA), whatever the size, as everywhere in the window.
const WORDS: f32 = 4.5;

#[test]
fn keycaps_and_badges_read_in_every_scheme() {
    let mut misses = String::new();
    let mut worst = (f32::MAX, "", String::new());
    for scheme in schemes::all() {
        let theme = Theme::from_scheme(scheme);
        let mut pairs: Vec<(String, Hsla, Hsla)> = vec![
            ("a key cap, `controls::key_cap`: text_faint on the lit floating tone".to_string(), theme.text_faint, design::hover(&theme, Tone::Floating)),
            ("a cap of the chosen palette row: text on the pressed floating tone".to_string(), theme.text, design::pressed(&theme, Tone::Floating)),
            ("a cap of another palette row: text_dim on the lit floating tone".to_string(), theme.text_dim, design::hover(&theme, Tone::Floating)),
            ("a cap of the selection bar, pointed at: text_faint on the picked floating tone".to_string(), theme.text_faint, design::selected(&theme, Tone::Floating)),
        ];
        for tone in Tone::ALL {
            pairs.push((format!("a key of a surface of the shell on {tone:?}: text_dim on the picked tone"), theme.text_dim, design::selected(&theme, tone)));
        }
        for (what, ink, fill) in pairs {
            let got = contrast(over(ink, fill), fill);
            if got < worst.0 {
                worst = (got, scheme.name, what.clone());
            }
            if got < WORDS {
                misses.push_str(&format!("{:<18} {what}: {got:.2}:1 (least {WORDS})\n", scheme.name));
            }
        }
    }
    println!("the faintest cap: {:.2}:1, {}, {}", worst.0, worst.1, worst.2);
    assert!(misses.is_empty(), "what a key cap says cannot be read (scheme, pair, contrast):\n{misses}");
}
