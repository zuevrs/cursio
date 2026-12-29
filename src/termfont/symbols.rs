//! The symbols that Cursio carries (build101 t2): "Symbols Nerd Font Mono" of the Nerd Fonts project, a font of pictures only (the arrows of
//! Powerline, the icons of a folder, a branch, a language) and not one letter. A prompt that draws them was an empty box on a Mac that has no
//! patched font. The font is made known to the text system and to macOS for this program alone, and is the last of the
//! families a pane draws a missing glyph from (`termfont::fallbacks`). Where the Mac has a copy of its own installed, that one is used and
//! this one is not made known. Where it came from, its licence and its hash are in `assets/fonts/NOTICE`.

/// The family as the font's own name table spells it, which is how a `fallback` list names it.
pub const FAMILY: &str = "Symbols Nerd Font Mono";

/// CoreText can keep the data provider after registration, so the bytes must outlive it.
fn font_bytes() -> &'static [u8] {
    #[cfg(target_os = "macos")]
    {
        static FONT: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        FONT.get_or_init(|| crate::i18n::resource_path("./fonts/SymbolsNerdFontMono-Regular.ttf").and_then(|path| std::fs::read(path).ok()).unwrap_or_default())
    }
    #[cfg(not(target_os = "macos"))]
    { include_bytes!("../../assets/fonts/SymbolsNerdFontMono-Regular.ttf") }
}

/// Makes the font known, for this program only, and says whether it is: to the text system (the list of families) and, on a Mac, to
/// CoreText, which is what a fallback is looked up by (the cascade list of a font names families, and CoreText knows only its own).
/// Nothing is installed, nothing is written, and asking twice does no harm. A test run does not ask (`termfont::listed` is the only caller and
/// is left out of it: a test never changes what the process's font system holds).
#[cfg(not(test))]
pub fn register(text_system: &gpui_kit::TextSystem) -> bool {
    let bytes = font_bytes();
    if bytes.is_empty() { return false; }
    let added = text_system.add_fonts(vec![std::borrow::Cow::Borrowed(bytes)]).is_ok();
    #[cfg(target_os = "macos")]
    {
        added && with_core_text(bytes)
    }
    #[cfg(not(target_os = "macos"))]
    {
        added
    }
}

/// The face to draw one symbol in where the text system cannot reach the carried font through a list of fallbacks: `own` is the face of the pane, `fallbacks` the
/// pane's list (`termfont::fallbacks`) and `glyphs` the glyph numbers that a face draws the symbol with. DirectWrite looks the families of such a list up among the fonts
/// that are installed, and the carried font was added to the text system and is not, so on Windows a symbol that the pane's own face has no glyph for comes out as that
/// face's empty box (glyph 0) with the family on the list. The family as the face itself is looked up among the added fonts too, and is the answer when it has the glyph.
/// None where the pane's face draws the symbol, where the list does not ask for the family (it was emptied), where the family has no glyph for it either, and on a Mac,
/// whose CoreText was told of the font (`register`) and finds it by the list.
pub fn face_for(own: &gpui_kit::Font, fallbacks: &[String], glyphs: impl Fn(&gpui_kit::Font) -> Vec<u32>) -> Option<gpui_kit::Font> {
    #[cfg(windows)]
    {
        let boxed = |face: &gpui_kit::Font| glyphs(face).contains(&0);
        if !fallbacks.iter().any(|name| name.as_str() == FAMILY) || !boxed(own) {
            return None;
        }
        let mut carried = gpui_kit::font(FAMILY);
        carried.weight = own.weight;
        (!boxed(&carried)).then_some(carried)
    }
    #[cfg(not(windows))]
    {
        let _ = (own, fallbacks, glyphs);
        None
    }
}

/// Registers the font with CoreText for the process: the calls of the system, with each object made here let go of here.
#[cfg(all(target_os = "macos", not(test)))]
fn with_core_text(bytes: &'static [u8]) -> bool {
    use std::ffi::c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGDataProviderCreateWithData(info: *mut c_void, data: *const c_void, size: usize, release: *const c_void) -> *const c_void;
        fn CGDataProviderRelease(provider: *const c_void);
        fn CGFontCreateWithDataProvider(provider: *const c_void) -> *const c_void;
        fn CGFontRelease(font: *const c_void);
    }
    #[link(name = "CoreText", kind = "framework")]
    unsafe extern "C" {
        fn CTFontManagerRegisterGraphicsFont(font: *const c_void, error: *mut *const c_void) -> bool;
    }
    // SAFETY: `bytes` is a static, so the provider that points into it never outlives it, and the provider and the font are released here
    // (CoreText keeps what it needs of the font); the error object that a failed registration hands back is released here too.
    unsafe {
        let provider = CGDataProviderCreateWithData(std::ptr::null_mut(), bytes.as_ptr().cast(), bytes.len(), std::ptr::null());
        if provider.is_null() {
            return false;
        }
        let font = CGFontCreateWithDataProvider(provider);
        CGDataProviderRelease(provider);
        if font.is_null() {
            return false;
        }
        let mut error: *const c_void = std::ptr::null();
        let done = CTFontManagerRegisterGraphicsFont(font, &mut error);
        CGFontRelease(font);
        if !error.is_null() {
            core_foundation::base::CFRelease(error);
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn u16_at(font: &[u8], at: usize) -> usize {
        u16::from_be_bytes([font[at], font[at + 1]]) as usize
    }

    fn u32_at(font: &[u8], at: usize) -> usize {
        u32::from_be_bytes([font[at], font[at + 1], font[at + 2], font[at + 3]]) as usize
    }

    /// Where a table of the font begins, by its tag.
    fn table(font: &[u8], tag: &[u8; 4]) -> Option<usize> {
        (0..u16_at(font, 4)).map(|n| 12 + n * 16).find(|at| &font[*at..*at + 4] == tag).map(|at| u32_at(font, at + 8))
    }

    /// Whether the font has a glyph for the character: its `cmap` tables of the formats 4 and 12, which are the ones the Nerd Fonts use.
    fn covers(font: &[u8], ch: char) -> bool {
        let cmap = table(font, b"cmap").expect("a font has a cmap");
        let code = ch as usize;
        (0..u16_at(font, cmap + 2)).any(|n| {
            let sub = cmap + u32_at(font, cmap + 8 + n * 8);
            match u16_at(font, sub) {
                12 => (0..u32_at(font, sub + 12)).any(|group| {
                    let at = sub + 16 + group * 12;
                    (u32_at(font, at)..=u32_at(font, at + 4)).contains(&code)
                }),
                4 if code < 0xffff => {
                    let segments = u16_at(font, sub + 6) / 2;
                    let ends = sub + 14;
                    let starts = ends + segments * 2 + 2;
                    let deltas = starts + segments * 2;
                    let offsets = deltas + segments * 2;
                    (0..segments).any(|s| {
                        let (start, end) = (u16_at(font, starts + s * 2), u16_at(font, ends + s * 2));
                        if code < start || code > end {
                            return false;
                        }
                        let (delta, offset) = (u16_at(font, deltas + s * 2), u16_at(font, offsets + s * 2));
                        let glyph = if offset == 0 {
                            (code + delta) & 0xffff
                        } else {
                            match u16_at(font, offsets + s * 2 + offset + (code - start) * 2) {
                                0 => 0,
                                glyph => (glyph + delta) & 0xffff,
                            }
                        };
                        glyph != 0
                    })
                }
                _ => false,
            }
        })
    }

    /// The family that the font's name table gives itself (name id 1), from a Windows or a Mac record.
    fn family_of(font: &[u8]) -> Option<String> {
        let names = table(font, b"name")?;
        let (count, strings) = (u16_at(font, names + 2), names + u16_at(font, names + 4));
        (0..count).find_map(|n| {
            let record = names + 6 + n * 12;
            if u16_at(font, record + 6) != 1 {
                return None;
            }
            let (length, at) = (u16_at(font, record + 8), strings + u16_at(font, record + 10));
            let bytes = &font[at..at + length];
            match u16_at(font, record) {
                3 | 0 => Some(String::from_utf16_lossy(&bytes.chunks(2).map(|pair| u16::from_be_bytes([pair[0], pair[1]])).collect::<Vec<_>>())),
                1 => Some(String::from_utf8_lossy(bytes).into_owned()),
                _ => None,
            }
        })
    }

    #[test]
    fn the_font_in_the_app_is_the_one_the_notice_describes() {
        assert_eq!(&font_bytes()[..4], &[0, 1, 0, 0], "a TrueType file");
        assert_eq!(font_bytes().len(), 2_610_012, "the size that the report and NOTICES.md give: a new font is a new decision, and a new line there");
        let notice = include_str!("../../assets/fonts/NOTICE");
        let hash = crate::sha256::hex(font_bytes());
        assert!(notice.contains(&hash), "assets/fonts/NOTICE names the hash of the font that is in the binary, {hash}");
        assert!(include_str!("../../assets/fonts/LICENSE").starts_with("The MIT License (MIT)"));
    }

    #[test]
    fn the_family_is_what_the_font_calls_itself_so_that_a_fallback_list_can_name_it() {
        assert_eq!(family_of(font_bytes()).as_deref(), Some(FAMILY));
        assert!(crate::termfont::DEFAULT_FALLBACKS.contains(&FAMILY), "the default list of families already names it");
    }

    #[test]
    fn a_prompt_glyph_that_no_other_font_has_is_asked_of_the_carried_font_last_and_a_persons_list_stays_first() {
        use crate::config::FontConfig;
        use crate::termfont::{DEFAULT_FALLBACKS, Look};
        // A Mac with no patched font: the carried family is what was made known (`listed`), beside the system's own.
        let installed: Vec<String> = ["Menlo", "Apple Color Emoji", FAMILY].map(String::from).to_vec();
        let glyph = '\u{e0b0}';
        assert!(covers(font_bytes(), glyph), "the Powerline arrow that the prompt draws is in the carried font");
        for (fallback, first) in [
            (None, None),
            (Some(vec!["Apple Color Emoji".to_string()]), Some("Apple Color Emoji")),
            (Some(vec!["Nope".to_string(), "apple color emoji".to_string()]), Some("Apple Color Emoji")),
            (Some(vec!["Nope".to_string()]), None),
        ] {
            let font = FontConfig { fallback, ..FontConfig::default() };
            let chain = Look::of(&font, &installed).fallbacks;
            assert_eq!(chain.last().map(String::as_str), Some(FAMILY), "the carried font is the last of {chain:?}");
            if let Some(first) = first {
                assert_eq!(chain.first().map(String::as_str), Some(first), "what the person named comes first in {chain:?}");
            }
            assert_eq!(chain.iter().filter(|name| name.as_str() == FAMILY).count(), 1, "once in {chain:?}");
        }
        // The default list is the one that names it, and a person who emptied the list has none of it.
        assert_eq!(DEFAULT_FALLBACKS[0], FAMILY);
        let none = FontConfig { fallback: Some(Vec::new()), ..FontConfig::default() };
        assert!(Look::of(&none, &installed).fallbacks.is_empty());
    }

    #[test]
    fn it_has_the_pictures_a_prompt_draws_and_not_one_letter_of_the_text() {
        // Powerline's arrows and branch, a folder, a house, a git branch of Devicons, the chevron, and a glyph of the plane above 0xffff
        // that the Material Design icons are in.
        for ch in ['\u{e0b0}', '\u{e0b1}', '\u{e0b2}', '\u{e0b3}', '\u{e0a0}', '\u{f07b}', '\u{f015}', '\u{e725}', '\u{f101}', '\u{f0001}', '\u{f1002}'] {
            assert!(covers(font_bytes(), ch), "{ch:?} is a picture that a prompt draws");
            assert!(crate::termfont::is_private_use(ch), "{ch:?} is in a private use area, where the symbol fonts put them");
        }
        // No letter, digit, space or punctuation: it fills in for symbols and never for text, which is why the family picker (that asks for
        // the width of i, m, W and 0) does not offer it, and why the text system will not take it for the font of a pane.
        for ch in ['a', 'm', 'W', '0', ' ', '-', '|', '\u{2500}', '\u{e9}', '日', '\u{1f600}'] {
            assert!(!covers(font_bytes(), ch), "{ch:?} is not a picture, and the font has none");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_symbol_that_the_pane_draws_as_a_box_is_drawn_in_the_carried_family_where_that_has_it() {
        use gpui_kit::{FontWeight, font};
        let own = font("Cascadia Mono");
        let list = vec!["Segoe UI Emoji".to_string(), FAMILY.to_string()];
        // Glyph 0 is the box of a font: the pane's face draws it, and the carried family draws the glyph that it has.
        let draws = |face: &gpui_kit::Font| if &*face.family == FAMILY { vec![42] } else { vec![0] };
        let carried = face_for(&own, &list, draws).expect("the carried family draws what the pane's face has no glyph for");
        assert_eq!(&*carried.family, FAMILY);
        assert!(carried.fallbacks.is_none(), "the family is the face itself and has no list of its own");
        // A heavier face asks for the family at its weight.
        assert_eq!(face_for(&own.clone().bold(), &list, draws).map(|face| face.weight), Some(FontWeight::BOLD));
        // Not where the pane's face has the glyph (a patched family), where the list does not ask for the family, or where the family has no glyph for it either.
        assert!(face_for(&own, &list, |_| vec![42]).is_none());
        assert!(face_for(&own, &[], draws).is_none());
        assert!(face_for(&own, &["Segoe UI Emoji".to_string()], draws).is_none());
        assert!(face_for(&own, &list, |_| vec![0]).is_none());
        // A symbol of two glyphs is a box when either is.
        assert!(face_for(&own, &list, |face| if &*face.family == FAMILY { vec![42, 43] } else { vec![7, 0] }).is_some());
    }

    #[cfg(not(windows))]
    #[test]
    fn where_the_list_reaches_the_carried_font_a_symbol_keeps_the_face_of_its_pane() {
        use gpui_kit::font;
        let own = font("Menlo");
        let list = vec![FAMILY.to_string()];
        assert!(face_for(&own, &list, |_| vec![0]).is_none(), "CoreText was told of the font, and a box is not asked about");
    }
}
