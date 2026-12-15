//! What the text of a pane is drawn with, decided in plain functions so that their tests need no fonts: which families
//! ship programming ligatures, which are monospace (from measured advances), which fallback families are installed,
//! how tall a cell is, when a shaped row has lost a cell, and how a symbol is made to fit its cell.

use crate::config::{FontConfig, LINE_HEIGHTS};
use alacritty_terminal::term::cell::Flags;

/// The symbols that Cursio carries in its binary, the last of the families a pane draws a missing glyph from (build101 t2).
pub mod symbols;
pub mod faux;
#[cfg(test)]
mod weight_tests;
// What `font.thin` takes off the weight that a pane is drawn at.
#[cfg(test)]
mod thin_tests;
#[cfg(test)]
mod style_tests;
// Which of the bold and italic faces a cell is drawn in (`font.bold_italic`).
#[cfg(test)]
mod bold_italic_tests;
pub(crate) use crate::font_cells as cells;

/// What the panes have always used for a line, as a multiple of the font size; `font.line_height` multiplies it.
pub const BASE_LINE: f32 = 1.32;

/// The fallback families that Cursio asks for when the config says none: the symbols of the Nerd Fonts, which the
/// system's own list does not know (emoji and CJK it does, and putting an emoji font first would turn the text
/// symbols of a prompt, such as the check mark or the heart, into pictures). The first of them is also the one that
/// Cursio carries (`symbols`), so a Mac that has neither installed still has it, and `fallbacks` puts it last.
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
/// those that are installed, each once, as the system writes them. Then the symbols that Cursio carries (`symbols`: they
/// are in `installed` once they were made known) come last, after the person's own list, so that a prompt's icons are
/// pictures and not boxes on a Mac with no patched font. A list that names them keeps the place it gave them, and `[]`
/// is none: the carried symbols too.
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
    if font.fallback.as_ref().is_none_or(|names| !names.is_empty())
        && let Some(carried) = installed_name(symbols::FAMILY, installed)
    {
        match out.iter().position(|name| *name == carried) {
            // The default list names it first, and a patched family that is installed is asked before it.
            Some(at) if font.fallback.is_none() => {
                let carried = out.remove(at);
                out.push(carried);
            }
            // The person's own list put it where they wanted it.
            Some(_) => {}
            None => out.push(carried),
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
    /// Whether the letters of the face that `font.style` names lean: the text of the pane is drawn in the leaning face of the family, and bold in its bold leaning one.
    pub italic: bool,
    /// Whether the bold and the italic that the family has no face for are drawn by hand (`font.bold_italic = "drawn"` or the older `font.force_styles`, `faux`).
    pub force_styles: bool,
    pub fallbacks: Vec<String>,
    /// How wide a cell is drawn, and how heavy the text is (`cells`).
    pub cell_width: cells::CellWidth,
    pub thicken: cells::Thicken,
    /// Whether text that asks for bold, and text that asks for italic, is drawn in those faces (`font.bold_italic`): a face that is left out is the regular one.
    pub draws_bold: bool,
    pub draws_italic: bool,
}

impl Default for Look {
    fn default() -> Self {
        Look {
            line_height: 1.0,
            ligatures: false,
            weight: crate::config::FontWeight::Regular,
            italic: false,
            force_styles: false,
            fallbacks: Vec::new(),
            cell_width: cells::CellWidth::default(),
            thicken: cells::Thicken::default(),
            draws_bold: true,
            draws_italic: true,
        }
    }
}

impl Look {
    pub fn of(font: &FontConfig, installed: &[String]) -> Look {
        let face = crate::font_face::parse(&font.style);
        // How thick the strokes are is read ONCE, here (his A1163d): from the word of `stroke_weight`, or from `weight`, `thin` and `thicken` as they always were where the file has no such word.
        let (weight, lighter, thicken) = font.strokes();
        let (faces, by_hand) = font.faces();
        Look {
            line_height: font.line_height,
            ligatures: ligatures_on(font),
            // The weight the text is drawn at: the one the file says, and `lighter` lighter than that (nothing at `normal`). A face that the file names (`font.style`) says its own
            // weight in place of the weight row's, and whether it leans.
            weight: face.map_or(weight, |face| face.weight).lighter(lighter),
            italic: face.is_some_and(|face| face.italic),
            force_styles: by_hand,
            fallbacks: fallbacks(font, installed),
            cell_width: font.cell_width,
            thicken,
            draws_bold: faces.bold(),
            draws_italic: faces.italic(),
        }
    }

    /// The flags of a cell as a pane draws it: text that asks for a face that the setting leaves out is drawn as if it had not asked, and what else the cell says (an underline, a strike-through,
    /// dim, inverse) stays as it is.
    pub fn drawn(&self, flags: Flags) -> Flags {
        let mut flags = flags;
        if !self.draws_bold {
            flags.remove(Flags::BOLD);
        }
        if !self.draws_italic {
            flags.remove(Flags::ITALIC);
        }
        flags
    }
}

/// What is said, once, when a family has no weights to tell apart and the file asks for a number (`font.weight = 350`): the text system has one
/// face to draw, and no number changes it. Quiet, as a line of the log: nothing in the window.
pub fn weight_without_axis_line(family: &str, number: u16) -> String {
    format!("config: font.weight {number} changes nothing for {family:?}: the family has one weight to draw")
}

/// Whether a family answers for different weights with different faces: what `face` gives for the thinnest weight the file may name and for the
/// heaviest are two. A family with one face (a bitmap font, a face that is not variable and has no bold) draws the same whatever number is asked.
pub fn has_weights_by<Face: PartialEq>(face: impl Fn(f32) -> Face) -> bool {
    face(f32::from(crate::config::FONT_WEIGHTS.0)) != face(f32::from(crate::config::FONT_WEIGHTS.1))
}

/// `has_weights_by` for the face that the text system gives a family.
#[cfg(not(test))]
pub fn has_weights(text_system: &gpui_kit::TextSystem, family: &gpui_kit::SharedString) -> bool {
    has_weights_by(|number| {
        let mut font = gpui_kit::font(family.clone());
        font.weight = gpui_kit::FontWeight(number);
        text_system.resolve_font(&font)
    })
}

/// A test has no fonts to ask (the text system of a window test gives one face to every name), so there every family has weights.
#[cfg(test)]
pub fn has_weights(_text_system: &gpui_kit::TextSystem, _family: &gpui_kit::SharedString) -> bool {
    true
}

/// Whether this family and number are told for the first time in `said`; they are put there, so the next ask is no longer the first.
pub fn first_telling(said: &mut Vec<(String, u16)>, family: &str, number: u16) -> bool {
    if said.iter().any(|(name, asked)| name.as_str() == family && *asked == number) {
        return false;
    }
    said.push((family.to_string(), number));
    true
}

/// A custom weight on a family that has no weights to show is told in the log, once for each family and number in a run.
pub fn note_weight_without_axis(text_system: &gpui_kit::TextSystem, family: &gpui_kit::SharedString, number: u16) {
    static SAID: std::sync::Mutex<Vec<(String, u16)>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut said) = SAID.lock() else { return };
    let first = first_telling(&mut said, family, number);
    drop(said);
    if first && !has_weights(text_system, family) {
        log::info!("{}", weight_without_axis_line(family, number));
    }
}

/// The families the system has, once they were asked, and the symbols that Cursio carries (`listed` makes them known first).
pub static INSTALLED: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();

/// The families the system has and, when it does not have the symbols of Nerd Fonts, the copy that Cursio carries, which is made known
/// to the text system and to macOS here, once, before anything asks for a font by name (`INSTALLED` is the only caller).
#[cfg(not(test))]
fn listed(text_system: &gpui_kit::TextSystem) -> Vec<String> {
    let mut names = text_system.all_font_names();
    // Asked before the copy is added, so that a family the person installed is told apart from ours and is the one that is used.
    if installed_name(symbols::FAMILY, &names).is_none() && symbols::register(text_system) {
        names.push(symbols::FAMILY.to_string());
    }
    names
}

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
        INSTALLED.get_or_init(|| listed(cx.text_system()))
    }
}

/// Starts the list of the families at the launch, on a thread of its own, so that it is made while the window is: the first frame waits for `installed` (a pane draws in the family that this Mac
/// is best at where the file names none), and the list is twenty milliseconds of the hundred and forty that the first frame is waited for. `installed` finds it done, or waits for the rest of
/// it (`OnceLock::get_or_init` holds the ones that ask until the first has answered), so nothing asks for a family before the list and the carried symbols are there. Where no thread could be
/// made the first to ask makes the list, as it did.
#[cfg(not(test))]
pub fn list_ahead(cx: &gpui_kit::App) {
    let text_system = cx.text_system().clone();
    let _ = std::thread::Builder::new().name("font-list".into()).spawn(move || {
        INSTALLED.get_or_init(|| listed(&text_system));
    });
}

/// A test asks for no list (`installed` gives it none).
#[cfg(test)]
pub fn list_ahead(_cx: &gpui_kit::App) {}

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
            let names = INSTALLED.get_or_init(|| listed(text_system));
            monospace_families(text_system, names)
        })
        .clone()
    }
}

/// Whether a family may be offered as the font of the text of a pane before it is even measured: not a name the system keeps for itself (it
/// begins with a dot), and not the font of pictures only that Cursio carries, which has no letter at all (the text system would only say so
/// in the log, for it has no `m`).
fn may_be_text(name: &str) -> bool {
    !name.starts_with('.') && !name.eq_ignore_ascii_case(symbols::FAMILY)
}

/// The families of these that are monospace, asked of the font system, which loads each one: so it is done off the
/// window's thread, once, and the answer kept. The names the system keeps for itself (they begin with a dot) are not
/// offered.
pub fn monospace_families(text_system: &gpui_kit::TextSystem, names: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|name| may_be_text(name))
        .filter(|name| {
            let id = text_system.resolve_font(&gpui_kit::font(name.to_string()));
            is_monospace(|ch| text_system.advance(id, gpui_kit::px(100.0), ch).ok().map(|advance| f32::from(advance.width)))
        })
        .cloned()
        .collect()
}

// What the word `stroke_weight` of the settings does to a pane (it was asked in the tests of `config`).
#[cfg(test)]
mod stroke_word_tests;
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
    fn the_symbols_cursio_carries_come_last_after_what_a_person_named_and_never_when_the_list_is_empty() {
        use symbols::FAMILY;
        // The carried copy is in `installed` once it was made known (`listed`).
        let there = installed(&["Menlo", "Apple Color Emoji", FAMILY]);
        let mut font = FontConfig::default();
        // Not said: the default list, and the carried family is its only symbols.
        assert_eq!(fallbacks(&font, &there), [FAMILY]);
        // A patched family of the person's own is asked first, whatever order the default list names them in; the carried one is last.
        assert_eq!(fallbacks(&font, &installed(&["Menlo", "Symbols Nerd Font", FAMILY])), ["Symbols Nerd Font", FAMILY]);
        // A list of their own comes first, whole and in its order, and the carried symbols follow it, also when none of the names is there.
        font.fallback = Some(vec!["Apple Color Emoji".into(), "Nope".into()]);
        assert_eq!(fallbacks(&font, &there), ["Apple Color Emoji", FAMILY]);
        font.fallback = Some(vec!["Nope".into()]);
        assert_eq!(fallbacks(&font, &there), [FAMILY]);
        // A list that names the family keeps the place it gave it, and the family is not there twice.
        font.fallback = Some(vec![FAMILY.to_ascii_uppercase(), "apple color emoji".into()]);
        assert_eq!(fallbacks(&font, &there), [FAMILY, "Apple Color Emoji"]);
        font.fallback = Some(vec!["Apple Color Emoji".into(), FAMILY.into(), "apple color emoji".into()]);
        assert_eq!(fallbacks(&font, &there), ["Apple Color Emoji", FAMILY]);
        // `[]` is none, the carried symbols too: it is how a person turns every fallback off.
        font.fallback = Some(Vec::new());
        assert!(fallbacks(&font, &there).is_empty());
        // Not made known (the system refused it): a family that the system does not have is never asked for.
        font.fallback = None;
        assert!(fallbacks(&font, &installed(&["Menlo", "Apple Color Emoji"])).is_empty());
        font.fallback = Some(vec!["Apple Color Emoji".into()]);
        assert_eq!(fallbacks(&font, &installed(&["Menlo", "Apple Color Emoji"])), ["Apple Color Emoji"]);
    }

    #[test]
    fn the_family_picker_never_offers_the_symbols_nor_a_name_the_system_keeps_for_itself_as_a_font_for_text() {
        assert!(may_be_text("Menlo") && may_be_text("JetBrains Mono") && may_be_text("Symbols Nerd Font"), "a font of the person's own is a font, whatever it holds");
        assert!(!may_be_text(symbols::FAMILY) && !may_be_text("SYMBOLS NERD FONT MONO") && !may_be_text("symbols nerd font mono"));
        assert!(!may_be_text(".SF NS Mono") && !may_be_text(".AppleSystemUIFont"));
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
        // Mended to the NEW range (pack_zone_s04, S4-TM05): a value out of range is held to the end it passed, and the ends are 0.75 and 2 now, not 0.9 and 1.6.
        assert_eq!(cell_height(13.0, 9.0, 2.0), cell_height(13.0, 2.0, 2.0), "a value out of range is held in it");
        assert_eq!(cell_height(13.0, 0.1, 2.0), cell_height(13.0, 0.75, 2.0), "and so is one below it");
        assert!(cell_height(13.0, 2.0, 2.0) > cell_height(13.0, 1.6, 2.0), "a line twice the usual is taller than one at the old most");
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

    /// The height of a cell is the other number that a pane lays itself out by (`element.rs`, with the width of `font_cells`): the font's size and
    /// the line it has always had, in points, snapped to whole device pixels, so it is the same on every screen to within half a device pixel.
    /// Windows has screens at 100, 125, 150 and 200 percent where a Mac has 1 and 2.
    #[test]
    fn the_height_of_a_cell_is_points_at_every_scale_of_windows_and_moves_by_no_more_than_half_a_device_pixel() {
        const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];
        for size in [10.0f32, 12.0, 13.0, 14.0, 16.0, 24.0] {
            let heights = SCALES.map(|scale| cell_height(size, 1.0, scale));
            for (height, scale) in heights.iter().zip(SCALES) {
                assert!((height - size * BASE_LINE).abs() <= 0.5 / scale + 1e-4, "a font of {size} is a cell {height} high at {scale}");
                assert!((height * scale - (height * scale).round()).abs() < 1e-3, "a cell {height} high is not whole device pixels at {scale}");
            }
            let (least, most) = heights.iter().fold((f32::MAX, f32::MIN), |(least, most), height| (least.min(*height), most.max(*height)));
            assert!(most - least <= 1.0 + 1e-4, "a font of {size} is a cell {least} high on one screen and {most} on another");
        }
    }
}
