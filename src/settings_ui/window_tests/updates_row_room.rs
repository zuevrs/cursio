//! The row of Cursio on the Updates page after a download failed: the state word and the buttons stand at the right of the reason where the line has room for both, in a window 860 points
//! wide (the narrowest that a Russian window is mostly met in) and in a wide one. The labels of Russian are longer than those of English, and the row asked a fixed room of 220 points
//! for its reason that left them none, so they stood under the reason in Russian and beside it in English. Where the buttons stand is read, never how big anything is.

use super::row_kit::Probing;
use super::*;
use crate::i18n::Lang;
use crate::update_check::download::Standing;

const LATEST: &str = "https://github.com/cursio-dev/cursio/releases/latest";
const NEWEST: &str = "0.1.0-alpha.99";

/// Whether the control of the row of Cursio stands beside its words, in a window `width` points wide that speaks `language`, after a download that failed for a short reason.
fn stands_beside_its_words(cx: &mut TestAppContext, language: Option<Lang>, width: f32) -> bool {
    let _speaking = language.map(crate::testkit::i18n::forced::speak);
    let _probing = Probing::on();
    let (_guard, handle, view) = settings_window(cx, Page::Updates, &Config::default());
    cx.update(|cx| {
        view.update(cx, |view, cx| {
            view.about.newer = Some((NEWEST.to_string(), LATEST.to_string()));
            view.update_standing(Standing::Failed("Bad checksum, so the file was removed".to_string()), cx);
        })
    });
    let boxes = super::welcome_settings::narrow(cx, handle, width, 900.0);
    for button in ["updates-state-cursio", "updates-retry-cursio", "updates-copy-cursio"] {
        assert!(boxes.has(button), "a failed download offers {button}");
    }
    let (words, control) = (boxes.at("settings-row-cursio"), boxes.at("settings-control-cursio"));
    control.y < words.bottom() - 2.0
}

#[gpui_kit::test]
fn a_failed_download_keeps_its_word_and_buttons_beside_its_reason_in_english_and_in_russian(cx: &mut TestAppContext) {
    for language in [None, Some(Lang::Ru)] {
        for width in [860.0, 1280.0] {
            assert!(stands_beside_its_words(cx, language, width), "{language:?} at {width}: the word and the buttons fell under the reason");
        }
    }
}
