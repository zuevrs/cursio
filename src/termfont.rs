//! What the text of a pane is drawn with, decided in plain functions so that their tests need no fonts: which families
//! ship programming ligatures, which are monospace (from measured advances), which fallback families are installed,
//! how tall a cell is, when a shaped row has lost a cell, and how a symbol is made to fit its cell.

use crate::config::{FontConfig, LINE_HEIGHTS};

/// What the panes have always used for a line, as a multiple of the font size; `font.line_height` multiplies it.
pub const BASE_LINE: f32 = 1.32;

/// The fallback families that Cursio asks for when the config says none: the symbols of the Nerd Fonts, which the
/// system's own list does not know (emoji and CJK it does, and putting an emoji font first would turn the text
/// symbols of a prompt, such as the check mark or the heart, into pictures).
pub const DEFAULT_FALLBACKS: [&str; 2] = ["Symbols Nerd Font Mono", "Symbols Nerd Font"];

/// Families that are made with programming ligatures, as their names are written with the spaces and the case taken
/// out, which is also how the Nerd Font patched ones begin (`JetBrainsMono Nerd Font`).
const SHIPS_LIGATURES: [&str; 14] = [
    "jetbrainsmono",
    "firacode",
    "cascadiacode",
    "cascadiamono",
    "iosevka",
    "hasklug",
    "hasklig",
    "monolisa",
    "victormono",
    "fantasquesansmono",
    "maplemono",
    "geistmono",
    "commitmono",
    "monaspace",
];

/// Whether a family is one that is made for ligatures: what the pane does when the config does not say.
pub fn ligatures_default(family: &str) -> bool {
    let key: String = family.chars().filter(|ch| ch.is_alphanumeric()).flat_map(char::to_lowercase).collect();
    SHIPS_LIGATURES.iter().any(|name| key.contains(name))
}

/// Whether a pane forms ligatures: what the config says, or what the family is made for.
pub fn ligatures_on(font: &FontConfig) -> bool {
    font.ligatures.unwrap_or_else(|| ligatures_default(&font.family))
}

/// The OpenType features that switch the ligatures of a font off (a font has some of them, and the rest are ignored
/// by it): contextual alternates, which most programming fonts use, and the common and contextual ligatures.
pub const LIGATURES_OFF: [(&str, u32); 3] = [("calt", 0), ("liga", 0), ("clig", 0)];
/// The same switched on, written out: it is what the font does by itself, said in other words so that a run of text
/// that is told apart from the one beside it by these words is shaped on its own and no ligature joins the two.
pub const LIGATURES_ON: [(&str, u32); 2] = [("calt", 1), ("liga", 1)];

/// Whether a family is monospace, from how far `i`, `m`, `W` and `0` move the pen: the same, to a hundredth. The
/// measuring is the caller's (a font system), which is why a test can say what a font measures.
pub fn is_monospace(advance: impl Fn(char) -> Option<f32>) -> bool {
    let mut widest = 0.0f32;
    let mut narrowest = f32::MAX;
    for ch in ['i', 'm', 'W', '0'] {
        match advance(ch) {
            Some(width) if width.is_finite() && width > 0.0 => {
                widest = widest.max(width);
                narrowest = narrowest.min(width);
            }
            _ => return false,
        }
    }
    widest - narrowest <= widest * 0.01
}

/// The family that is installed under this name, as the system writes it (the case of what was typed is not asked).
pub fn installed_name(name: &str, installed: &[String]) -> Option<String> {
    let name = name.trim();
    installed.iter().find(|font| font.eq_ignore_ascii_case(name)).cloned()
}

/// The families a pane draws a missing glyph from: the config's names, or Cursio's own when it names none, and only
/// those that are installed, each once, as the system writes them.
pub fn fallbacks(font: &FontConfig, installed: &[String]) -> Vec<String> {
    let wanted: Vec<&str> = match &font.fallback {
        Some(names) => names.iter().map(String::as_str).collect(),
        None => DEFAULT_FALLBACKS.to_vec(),
    };
    let mut out: Vec<String> = Vec::new();
    for name in wanted {
        if let Some(found) = installed_name(name, installed)
            && !out.contains(&found)
        {
            out.push(found);
        }
    }
    out
}

/// What was typed in the field of the families, as a list: names between commas, with no blanks round them and none
/// twice.
pub fn parse_list(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for name in text.split([',', ';']) {
        let name = name.trim();
        if !name.is_empty() && !out.iter().any(|seen| seen.eq_ignore_ascii_case(name)) {
            out.push(name.to_string());
        }
    }
    out.truncate(crate::config::MOST_FALLBACKS);
    out
}

/// The list as the field shows it.
pub fn list_text(names: &[String]) -> String {
    names.join(", ")
}

/// Each name of a typed list, and whether it is installed (the field puts a check mark at the ones that are).
pub fn checked(text: &str, installed: &[String]) -> Vec<(String, bool)> {
    parse_list(text).into_iter().map(|name| { let there = installed_name(&name, installed).is_some(); (name, there) }).collect()
}

/// The height of a cell in points: the size of the font, the line the panes have always had and what `font.line_height`
/// makes of it, snapped to whole device pixels so that the rectangles of the rows meet.
pub fn cell_height(font_size: f32, line_height: f32, scale: f32) -> f32 {
    let line_height = if line_height.is_finite() { line_height.clamp(LINE_HEIGHTS.0, LINE_HEIGHTS.1) } else { 1.0 };
    (font_size * BASE_LINE * line_height * scale).round().max(1.0) / scale
}

/// Whether a row came back from the font with fewer glyphs than it has cells: some glyph stands for several characters
/// (a ligature that is one glyph, `fi` in a proportional family), and the cells that follow it, which the toolkit hands
/// out one to a glyph, would all sit one place too far to the left.
pub fn lost_cells(glyphs: usize, cells: usize) -> bool {
    glyphs < cells
}

/// A character of the private use areas: where the symbol fonts put their pictures (powerline, icons).
pub fn is_private_use(ch: char) -> bool {
    matches!(ch as u32, 0xe000..=0xf8ff | 0xf_0000..=0xf_fffd | 0x10_0000..=0x10_fffd)
}

/// A regional indicator, the letter two of which make a flag. The grid gives each one cell, the font draws the pair as one.
pub fn is_regional(ch: char) -> bool {
    ('\u{1f1e6}'..='\u{1f1ff}').contains(&ch)
}

/// The font size at which a glyph of this natural width fits the width it is given, or the size itself when it
/// already does (a glyph that is a little narrower is left as it is, and centred by the caller).
pub fn fit_size(font_size: f32, natural: f32, room: f32) -> f32 {
    if !(natural.is_finite() && room.is_finite()) || natural <= 0.0 || room <= 0.0 || natural <= room * 1.02 {
        font_size
    } else {
        font_size * room / natural
    }
}

/// How many cells a symbol is given: one, or two when it is clearly wider than one and the cell after it is blank
/// (an icon that a prompt follows with a space is drawn over both, as the Nerd Fonts' wide variants are).
pub fn symbol_cells(natural: f32, cell: f32, next_is_blank: bool) -> usize {
    if next_is_blank && natural > cell * 1.25 { 2 } else { 1 }
}

/// What a pane draws its text with besides its family and size: the words of `[font]` that the drawing reads, with
/// what the config leaves out filled in.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub line_height: f32,
    pub ligatures: bool,
    pub weight: crate::config::FontWeight,
    pub fallbacks: Vec<String>,
}

impl Default for Look {
    fn default() -> Self {
        Look { line_height: 1.0, ligatures: false, weight: crate::config::FontWeight::Regular, fallbacks: Vec::new() }
    }
}

impl Look {
    pub fn of(font: &FontConfig, installed: &[String]) -> Look {
        Look { line_height: font.line_height, ligatures: ligatures_on(font), weight: font.weight, fallbacks: fallbacks(font, installed) }
    }
}

/// The families the system has, once they were asked.
pub static INSTALLED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

#[cfg(test)]
std::thread_local! {
    static FONT_LOOKUP_COUNT: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    static MONO_TEST: std::cell::RefCell<Option<Vec<String>>> = const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn font_lookup_count() -> usize {
    FONT_LOOKUP_COUNT.with(std::cell::Cell::get)
}

#[cfg(test)]
pub fn reset_font_lookup_count() {
    MONO_TEST.with(|slot| *slot.borrow_mut() = None);
    FONT_LOOKUP_COUNT.with(|slot| slot.set(0));
}

#[cfg(test)]
fn discover_monospace_for_test(text_system: &gpui_kit::TextSystem) -> Vec<String> {
    let _ = monospace_families(text_system, &[]);
    MONO_TEST.with(|slot| {
        let mut guard = slot.borrow_mut();
        if let Some(cached) = guard.as_ref() {
            return cached.clone();
        }
        FONT_LOOKUP_COUNT.with(|count| count.set(count.get() + 1));
        let list = vec![
            "Menlo".into(),
            "Monaco".into(),
            "SF Mono".into(),
            "JetBrains Mono".into(),
            "Fira Code".into(),
            "Courier New".into(),
        ];
        *guard = Some(list.clone());
        list
    })
}

/// The families the system has, asked once: listing them takes a while, and a family that is installed while Cursio
/// is open is found when it opens again.
pub fn installed(cx: &gpui_kit::App) -> &'static [String] {
    #[cfg(test)]
    {
        let _ = cx;
        INSTALLED.get_or_init(Vec::new)
    }
    #[cfg(not(test))]
    {
        INSTALLED.get_or_init(|| cx.text_system().all_font_names())
    }
}

/// Discovers the installed monospace families once off the window thread. In tests this uses a deterministic list and
/// increments the lookup counter without calling CoreText.
pub fn discover_monospace(text_system: &gpui_kit::TextSystem) -> Vec<String> {
    #[cfg(test)]
    {
        discover_monospace_for_test(text_system)
    }
    #[cfg(not(test))]
    {
        static MONO: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
        MONO.get_or_init(|| {
            let names = INSTALLED.get_or_init(|| text_system.all_font_names());
            monospace_families(text_system, names)
        })
        .clone()
    }
}

/// The families of these that are monospace, asked of the font system, which loads each one: so it is done off the
/// window's thread, once, and the answer kept. The names the system keeps for itself (they begin with a dot) are not
/// offered.
pub fn monospace_families(text_system: &gpui_kit::TextSystem, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !name.starts_with('.'))
        .filter(|name| {
            let id = text_system.resolve_font(&gpui_kit::font(name.to_string()));
            is_monospace(|ch| text_system.advance(id, gpui_kit::px(100.0), ch).ok().map(|advance| f32::from(advance.width)))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn installed(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| name.to_string()).collect()
    }

    #[test]
    fn ligatures_are_on_by_default_for_the_families_made_for_them_and_off_for_the_rest() {
        for family in [
            "JetBrains Mono",
            "JetBrainsMono Nerd Font",
            "Fira Code",
            "FiraCode Nerd Font Mono",
            "Cascadia Code",
            "Cascadia Mono PL",
            "Iosevka",
            "Iosevka Term",
            "Hasklug Nerd Font",
            "Monaspace Neon",
            "MonoLisa",
        ] {
            assert!(ligatures_default(family), "{family}");
        }
        for family in ["Menlo", "Monaco", "SF Mono", "Courier New", "Andale Mono", "PT Mono", "Hack", "Source Code Pro", "IBM Plex Mono", "Fira Mono", ""] {
            assert!(!ligatures_default(family), "{family}");
        }
    }

    #[test]
    fn the_config_beats_the_family_on_ligatures() {
        let mut font = FontConfig::default();
        assert!(!ligatures_on(&font));
        font.ligatures = Some(true);
        assert!(ligatures_on(&font));
        font.family = "Fira Code".to_string();
        assert!(ligatures_on(&font));
        font.ligatures = Some(false);
        assert!(!ligatures_on(&font));
        font.ligatures = None;
        assert!(ligatures_on(&font), "left out, the family decides");
    }

    #[test]
    fn a_family_is_monospace_when_four_letters_of_different_widths_move_the_pen_the_same() {
        let mono = |ch: char| Some(if ch.is_ascii() { 7.8 } else { 15.6 });
        assert!(is_monospace(mono));
        // A hair of difference in what the font reports is still monospace; a tenth is not.
        assert!(is_monospace(|ch| Some(if ch == 'i' { 7.81 } else { 7.8 })));
        let proportional = |ch: char| Some(match ch { 'i' => 3.0, 'm' => 11.0, 'W' => 12.0, _ => 7.0 });
        assert!(!is_monospace(proportional));
        assert!(!is_monospace(|ch| if ch == 'W' { None } else { Some(7.8) }), "a font with no W is not trusted");
        assert!(!is_monospace(|_| Some(0.0)));
        assert!(!is_monospace(|_| Some(f32::NAN)));
    }

    #[test]
    fn only_installed_families_are_asked_for_and_each_once_as_the_system_writes_them() {
        let there = installed(&["Menlo", "Symbols Nerd Font Mono", "Apple Color Emoji"]);
        let mut font = FontConfig::default();
        // Not said: the Nerd Font symbols that are installed, and nothing else.
        assert_eq!(fallbacks(&font, &there), ["Symbols Nerd Font Mono"]);
        assert!(fallbacks(&font, &installed(&["Menlo"])).is_empty(), "none installed is none, not an error");
        font.fallback = Some(vec!["apple color emoji".into(), "Nope".into(), "SYMBOLS NERD FONT MONO".into(), "Apple Color Emoji".into()]);
        assert_eq!(fallbacks(&font, &there), ["Apple Color Emoji", "Symbols Nerd Font Mono"]);
        font.fallback = Some(Vec::new());
        assert!(fallbacks(&font, &there).is_empty(), "[] is none, whatever is installed");
    }

    #[test]
    fn a_typed_list_is_names_between_commas_each_once_and_says_which_are_installed() {
        assert_eq!(parse_list(" A ,B;  c ,, a "), ["A", "B", "c"]);
        assert!(parse_list("  , ;").is_empty());
        assert_eq!(parse_list(&"x,".repeat(40)), ["x"]);
        let names: Vec<String> = (0..40).map(|n| format!("F{n}")).collect();
        assert_eq!(parse_list(&list_text(&names)).len(), crate::config::MOST_FALLBACKS);
        let there = installed(&["Menlo", "Apple Color Emoji"]);
        assert_eq!(
            checked("menlo, Nope,Apple Color Emoji", &there),
            [("menlo".to_string(), true), ("Nope".to_string(), false), ("Apple Color Emoji".to_string(), true)]
        );
    }

    #[test]
    fn a_cell_is_as_tall_as_the_panes_have_always_had_it_unless_the_config_says_otherwise() {
        // The old formula, for every size the settings offer and both kinds of screen.
        for scale in [1.0f32, 2.0, 3.0] {
            for size in 9..=32 {
                let size = size as f32;
                let old = (size * 1.32 * scale).round().max(1.0) / scale;
                assert_eq!(cell_height(size, 1.0, scale), old, "{size} at {scale}");
            }
        }
        assert_eq!(cell_height(13.0, 1.0, 2.0), 17.0);
        assert!(cell_height(13.0, 1.5, 2.0) > cell_height(13.0, 1.0, 2.0));
        assert!(cell_height(13.0, 0.9, 2.0) < cell_height(13.0, 1.0, 2.0));
        // Whole device pixels, and a number that is no number is the old line.
        let tall = cell_height(13.0, 1.23, 2.0);
        assert_eq!((tall * 2.0).fract(), 0.0);
        assert_eq!(cell_height(13.0, f32::NAN, 2.0), cell_height(13.0, 1.0, 2.0));
        assert_eq!(cell_height(13.0, 9.0, 2.0), cell_height(13.0, 1.6, 2.0), "a value out of range is held in it");
    }

    #[test]
    fn a_row_has_lost_cells_when_it_has_fewer_glyphs_than_cells() {
        assert!(!lost_cells(10, 10));
        assert!(!lost_cells(12, 10), "marks that are glyphs of their own do not move anything");
        assert!(lost_cells(9, 10));
    }

    #[test]
    fn the_letters_of_flags_are_regional_indicators_and_no_other_letter_is() {
        assert!(is_regional('\u{1f1f7}') && is_regional('\u{1f1fa}') && is_regional('\u{1f1e6}') && is_regional('\u{1f1ff}'));
        assert!(!is_regional('R') && !is_regional('\u{1f1e5}') && !is_regional('\u{1f200}') && !is_regional('\u{1f600}'));
    }

    #[test]
    fn the_private_use_areas_are_the_symbol_fonts_and_nothing_else_is() {
        for ch in ['\u{e0b0}', '\u{e0a0}', '\u{f015}', '\u{f121}', '\u{f8ff}', '\u{f0001}', '\u{100000}'] {
            assert!(is_private_use(ch), "{ch:?}");
        }
        for ch in ['a', ' ', '\u{2500}', '\u{1f600}', '\u{d7ff}', '日'] {
            assert!(!is_private_use(ch), "{ch:?}");
        }
    }

    #[test]
    fn a_symbol_is_made_to_fit_its_cells_and_a_wide_one_takes_a_blank_neighbour() {
        // Fits: left as it is.
        assert_eq!(fit_size(13.0, 8.0, 8.0), 13.0);
        assert_eq!(fit_size(13.0, 8.1, 8.0), 13.0, "two percent is not worth a smaller size");
        assert_eq!(fit_size(13.0, 5.0, 8.0), 13.0);
        // Too wide: smaller, so that it is exactly the room wide.
        assert_eq!(fit_size(13.0, 16.0, 8.0), 6.5);
        assert_eq!(fit_size(13.0, 0.0, 8.0), 13.0);
        assert_eq!(fit_size(13.0, f32::NAN, 8.0), 13.0);
        // One cell, unless it is clearly wider and the next cell is blank.
        assert_eq!(symbol_cells(8.0, 8.0, true), 1);
        assert_eq!(symbol_cells(16.0, 8.0, true), 2);
        assert_eq!(symbol_cells(16.0, 8.0, false), 1);
        assert_eq!(symbol_cells(9.0, 8.0, true), 1);
    }

    #[test]
    fn font_lookup_counter_is_isolated_per_test_thread() {
        std::thread::scope(|s| {
            let mut handles = Vec::new();
            for t in 0..2 {
                handles.push(s.spawn(move || {
                    for i in 0..200 {
                        reset_font_lookup_count();
                        assert_eq!(font_lookup_count(), 0);
                        for _ in 0..(t + (i % 3)) {
                            FONT_LOOKUP_COUNT.with(|c| c.set(c.get() + 1));
                        }
                        assert_eq!(font_lookup_count(), t + (i % 3));
                    }
                }));
            }
            for h in handles {
                h.join().unwrap();
            }
        });
    }
}
