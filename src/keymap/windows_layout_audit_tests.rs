//! The nine layouts of the golden audit (`audit_golden.txt`: US, French AZERTY, Turkish Q, Russian, German QWERTZ, Dvorak, Colemak, Greek, Hebrew) asked of Windows itself (b4128). The
//! golden is the answer of a Mac and of a second program; `win_layout_fixtures_tests` holds seven of these nine as a Windows once said them (Turkish Q and Colemak were never asked of one),
//! and the test of `system.rs` loads those seven and leaves them in the session. Here each layout is loaded by its id with `KLF_NOTELLSHELL` and nothing else (no `KLF_ACTIVATE`, no
//! registry, no language bar: nothing of the person's input settings changes), each key is asked the way GPUI asks it (`MapVirtualKeyExW` for the virtual key and its character,
//! `ToUnicodeEx` with Shift held and bit 2 of the flags, which leaves a dead key waiting as it was), and a layout that this run loaded is unloaded before the next. One that the session had
//! already is left as it was, and so are the seven of that test (it reads them with its own calls, and an unload is not counted), so the layouts that were there at the start are there at the end.
//! A layout that Windows does not have is a `SKIPPED:` line and no failure.
//!
//! The Mac's golden cannot be this Windows's answer chord for chord, and three things differ by design: Windows has no Command row, so a Russian, Greek or Hebrew keyboard is not read from the Latin
//! row as the Mac reads it; Apple's table of moved shortcuts (`cmd-[` is `cmd-ö` on a German keyboard) has no counterpart here; and the Mac's layouts of the same name type other signs on some keys. The
//! table `GOLDEN_DIFFERS` is every chord of the old keymap (with Command read as Control, which is what the table does on a PC) where this Windows and the golden do not say the same, so a difference
//! that is new, or one that has gone, fails here and is looked at; the golden itself is not edited. One row of it (Turkish Q, `cmd-shift-'`) is no difference of the layouts: the key right of the `ş`
//! types `i`, GPUI names it by its sign with Shift (`ctrl-İ`) as it does every key of a sign, and the model reads a small letter and keeps Shift (`MODEL_GAPS`), so it finds no twin there.

use super::chord::{Chord, Mods};
use super::layout::{Layout, POSITIONS, Reach, SCAN_CODES};
use super::win_layout_fixtures_tests::layouts as fixtures;
use super::windows::{ENTRIES, Plan};
use std::sync::OnceLock;

#[link(name = "user32")]
unsafe extern "system" {
    fn LoadKeyboardLayoutW(klid: *const u16, flags: u32) -> isize;
    fn UnloadKeyboardLayout(layout: isize) -> i32;
    fn GetKeyboardLayoutList(count: i32, list: *mut isize) -> i32;
    fn MapVirtualKeyExW(code: u32, map_type: u32, layout: isize) -> u32;
    fn ToUnicodeEx(vkey: u32, scan: u32, state: *const u8, buffer: *mut u16, length: i32, flags: u32, layout: isize) -> i32;
}

/// The shell (the language indicator of the task bar) is not told that a layout was loaded. Nothing else is asked of the load.
const KLF_NOTELLSHELL: u32 = 0x80;
const MAPVK_VK_TO_CHAR: u32 = 2;
const MAPVK_VSC_TO_VK_EX: u32 = 3;
const VK_SHIFT: usize = 0x10;
/// `ToUnicode` flags: bit 2 leaves the dead key that is waiting in the thread alone (what `system.rs` asks), and GPUI asks with 0x5.
const KEEP_STATE: u32 = 0x4;
const GPUI_FLAGS: u32 = 0x5;

/// The nine, each with the id that Windows 11 has for it. Colemak is `00060409` there, and a layout of that id that does not have Colemak's home row fails the test of `tell`.
const NINE: [(&str, &str); 9] = [
    ("US", "00000409"),
    ("French AZERTY", "0000040C"),
    ("Turkish Q", "0000041F"),
    ("Russian", "00000419"),
    ("German QWERTZ", "00000407"),
    ("Dvorak", "00010409"),
    ("Colemak", "00060409"),
    ("Greek", "00000408"),
    ("Hebrew", "0000040D"),
];

/// A key that tells each layout from the others, as `(layout, the legend of the key on a US keyboard, what GPUI names it as, what it types with Shift)`.
const TELL: [(&str, &str, &str, &str); 9] = [
    ("US", "q", "q", "Q"),
    ("French AZERTY", "q", "a", "A"),
    ("Turkish Q", "'", "i", "İ"),
    ("Russian", "q", "q", "Й"),
    ("German QWERTZ", "y", "z", "Z"),
    ("Dvorak", "q", "'", "\""),
    ("Colemak", "s", "r", "R"),
    ("Greek", "s", "s", "Σ"),
    ("Hebrew", "'", ",", "\""),
];

/// What the system says of one key of one layout.
#[derive(Clone, Debug)]
struct Key {
    /// The virtual key that the layout gives the scan code; 0 where it gives none.
    vk: u32,
    /// `MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR)`: the character in the low word and the dead key flag in the high one.
    typed: u32,
    /// What `ToUnicodeEx` makes of the key with Shift held, asked with `KEEP_STATE` and with `GPUI_FLAGS`: a dead key by its mark, nothing for a control character.
    shifted: [Option<String>; 2],
}

impl Key {
    /// What GPUI names the key as with nothing held (`get_key_from_vkey`): the character of the virtual key, in small letters if it is ASCII.
    fn plain(&self) -> Option<String> {
        char::from_u32(self.typed & 0xFFFF).filter(|c| *c != '\0').map(|c| c.to_ascii_lowercase().to_string())
    }
}

/// The virtual keys whose Shift GPUI spends on the sign (`need_to_convert_to_shifted_key`): the keys of the signs, and the digits. The letters are not among them: Shift stays on a letter.
fn shift_is_spent(vk: u32) -> bool {
    matches!(vk, 0xC0 | 0xBD | 0xBB | 0xDB | 0xDC | 0xDD | 0xBA | 0xDE | 0xBC | 0xBE | 0xBF | 0xE2 | 0xDF | 0xC1) || (0x30..=0x39).contains(&vk)
}

/// What GPUI names a press of the key as, with Shift held or not (`get_keystroke_key`): the key and whether Shift is still held, or nothing where the press makes no keystroke.
fn named(key: &Key, shift: bool) -> Option<(String, bool)> {
    if key.vk == 0 {
        return None;
    }
    if shift && shift_is_spent(key.vk) {
        return key.shifted[1].clone().map(|sign| (sign, false));
    }
    key.plain().map(|plain| (plain, shift))
}

/// The layouts that the session has, sorted: `GetKeyboardLayoutList`.
fn session_layouts() -> Vec<isize> {
    // SAFETY: the first call is asked for the count alone; the second gets room for that many handles and says how many.
    let count = unsafe { GetKeyboardLayoutList(0, std::ptr::null_mut()) };
    let mut list = vec![0isize; count.max(0) as usize];
    // SAFETY: `list` has room for `count` handles.
    let got = unsafe { GetKeyboardLayoutList(count, list.as_mut_ptr()) };
    list.truncate(got.max(0) as usize);
    list.sort_unstable();
    list
}

/// `ToUnicodeEx` for the key with Shift held.
fn shifted_text(handle: isize, vk: u32, scan: u32, flags: u32) -> Option<String> {
    let mut state = [0u8; 256];
    state[VK_SHIFT] = 0x80;
    let mut buffer = [0u16; 8];
    // SAFETY: `state` is the 256 bytes that the call reads, and `buffer` is as long as it is told.
    let length = unsafe { ToUnicodeEx(vk, scan, state.as_ptr(), buffer.as_mut_ptr(), buffer.len() as i32, flags, handle) };
    match length {
        length if length > 0 => String::from_utf16(&buffer[..length as usize]).ok().filter(|text| text.chars().next().is_some_and(|c| !c.is_control())),
        length if length < 0 => String::from_utf16(&buffer[..length.unsigned_abs() as usize]).ok(),
        _ => None,
    }
}

/// The key of a scan code on a loaded layout.
fn ask(handle: isize, scan: u32) -> Key {
    // SAFETY: calls into user32 with a handle that `LoadKeyboardLayoutW` gave and that has not been unloaded.
    let vk = unsafe { MapVirtualKeyExW(scan, MAPVK_VSC_TO_VK_EX, handle) };
    if vk == 0 {
        return Key { vk, typed: 0, shifted: [None, None] };
    }
    // SAFETY: as above.
    let typed = unsafe { MapVirtualKeyExW(vk, MAPVK_VK_TO_CHAR, handle) };
    Key { vk, typed, shifted: [KEEP_STATE, GPUI_FLAGS].map(|flags| shifted_text(handle, vk, scan, flags)) }
}

/// What this run read of one layout: its keys, or none where Windows has no layout of that id.
struct Read {
    name: &'static str,
    klid: &'static str,
    keys: Option<Vec<Key>>,
}

/// Loads the layout of this id, reads each key of the main block, and unloads it again when this run was the one that loaded it: one that the session had stays, and is never unloaded here. Unloading
/// is not counted (a second load of one id gives the same handle and a single unload takes it from everyone in the process), and the test of `system.rs` loads the seven layouts that the fixtures hold,
/// keeps them, and reads them with its own calls, which an unload here would cut under it where the two run at once: so those seven are left in the session if this run was the one that loaded them, and
/// the other two (nothing else loads them) are unloaded.
fn read_one(klid: &str) -> Option<Vec<Key>> {
    let wide: Vec<u16> = klid.encode_utf16().chain(std::iter::once(0)).collect();
    let there = session_layouts();
    let kept_by_the_fixtures = fixtures().iter().any(|(_, id, _)| *id == klid);
    // SAFETY: the id is a text ending in NUL that lives through the call; `KLF_NOTELLSHELL` asks for no activation and no change of the list that the person has.
    let handle = unsafe { LoadKeyboardLayoutW(wide.as_ptr(), KLF_NOTELLSHELL) };
    if handle == 0 {
        return None;
    }
    let keys: Vec<Key> = SCAN_CODES.iter().map(|scan| ask(handle, *scan)).collect();
    if !there.contains(&handle) && !kept_by_the_fixtures {
        // SAFETY: a handle that this call loaded and that nothing here has activated.
        let gone = unsafe { UnloadKeyboardLayout(handle) };
        assert_ne!(gone, 0, "{klid}: the layout that this run loaded is not unloaded");
        assert!(!session_layouts().contains(&handle), "{klid}: the layout that this run unloaded is still in the session");
    }
    Some(keys)
}

/// The nine, read once for all the tests of this file. The layouts that the session had at the start are there at the end.
fn read_nine() -> &'static [Read] {
    static READ: OnceLock<Vec<Read>> = OnceLock::new();
    READ.get_or_init(|| {
        let start = session_layouts();
        let read: Vec<Read> = NINE
            .iter()
            .map(|&(name, klid)| {
                let keys = read_one(klid);
                if keys.is_none() {
                    eprintln!("SKIPPED: Windows has no layout {klid} ({name}): the audit of it is not made here");
                }
                Read { name, klid, keys }
            })
            .collect();
        let end = session_layouts();
        assert!(start.iter().all(|handle| end.contains(handle)), "a layout that the session had is gone: {start:x?} then {end:x?}");
        read
    })
}

/// The layouts that were read: name, id, keys.
fn present() -> impl Iterator<Item = (&'static str, &'static str, &'static [Key])> {
    read_nine().iter().filter_map(|read| read.keys.as_deref().map(|keys| (read.name, read.klid, keys)))
}

/// The layout as the model of `layout.rs` holds it, from the cells that `system.rs` makes of a layout it reads: what GPUI names the key as, and what Shift types with `KEEP_STATE`.
fn model(keys: &[Key]) -> Layout {
    Layout::windows(keys.iter().map(|key| [key.plain().unwrap_or_default(), key.shifted[0].clone().unwrap_or_default()]).collect())
}

fn held(words: &str) -> Mods {
    words.split('-').fold(Mods::NONE, |mods, word| match word {
        "ctrl" => Mods { ctrl: true, ..mods },
        "alt" => Mods { alt: true, ..mods },
        "shift" => Mods { shift: true, ..mods },
        other => panic!("{other} is not a modifier"),
    })
}

fn place(legend: &str) -> usize {
    POSITIONS.iter().position(|(_, one)| *one == legend).unwrap_or_else(|| panic!("no key {legend}"))
}

/// The same chord with a PC's Control where the Mac's chord has Command, which is what the table of Windows does with every chord it takes from the Mac's.
fn pc(chord: &Chord) -> Chord {
    Chord { mods: Mods { ctrl: chord.mods.ctrl || chord.mods.cmd, cmd: false, ..chord.mods }, key: chord.key.clone() }
}

fn chord(text: &str) -> Chord {
    Chord::parse(text).unwrap_or_else(|| panic!("{text} is not a chord"))
}

fn shown(chord: &Option<Chord>) -> String {
    chord.as_ref().map_or_else(|| "no keystroke".to_string(), Chord::unparse)
}

/// The rows of a pinned table: the text of the constant, which starts on the line after its quote.
fn rows_of(pinned: &str) -> &str {
    pinned.strip_prefix('\n').unwrap_or(pinned)
}

#[test]
fn the_nine_layouts_are_read_off_windows_the_flags_agree_and_the_fixtures_are_what_it_says() {
    let mut seen = 0;
    for (name, klid, keys) in present() {
        seen += 1;
        assert!(keys.iter().filter(|key| key.vk != 0).count() >= 47, "{name}: Windows gives a virtual key to the keys of the main block");
        for (key, (_, legend)) in keys.iter().zip(POSITIONS) {
            assert_eq!(key.shifted[0], key.shifted[1], "{name}: the key of {legend:?} with Shift types the same with the flags of `system.rs` and of GPUI");
        }
        let (_, legend, plain, shifted) = TELL.iter().find(|(who, ..)| *who == name).expect("a key that tells the layout");
        let key = &keys[place(legend)];
        assert_eq!((key.plain().as_deref(), key.shifted[1].as_deref()), (Some(*plain), Some(*shifted)), "{name} ({klid}): the key of {legend:?} is not the layout's: another layout is under this id");
        // The fixtures of the layouts that have them are what this Windows says, key by key and with Shift or not (`system.rs` asks the same of the seven).
        if let Some((_, _, fixture)) = fixtures().into_iter().find(|(_, id, _)| *id == klid) {
            let read = model(keys);
            for (position, (_, legend)) in POSITIONS.iter().enumerate() {
                for shift in [Mods::NONE, Mods::NONE.with_shift(true)] {
                    assert_eq!(read.delivered(position, shift), fixture.delivered(position, shift), "{name} ({klid}), the key of {legend:?} with {shift:?}");
                }
            }
        }
    }
    assert!(seen > 0, "no layout of the nine could be loaded: the audit asked nothing of Windows");
}

/// Where the model of `layout.rs` is not what GPUI names a press as: one row for each press, as `layout, key, held, what GPUI names, what the model delivers`. The model puts the key
/// into the class of the signs (Shift spent on it) when its plain cell is not a small ASCII letter, which is not the class that GPUI reads (the virtual key's).
const MODEL_GAPS: &str = r##"
Turkish Q	'	ctrl-shift	ctrl-İ	ctrl-shift-i
Turkish Q	'	alt-shift	alt-İ	alt-shift-i
"##;

#[test]
fn what_gpui_names_a_press_as_is_what_the_model_delivers_on_each_of_the_nine_but_the_pinned_presses() {
    let mut differ = String::new();
    for (name, _, keys) in present() {
        let layout = model(keys);
        for (position, key) in keys.iter().enumerate() {
            for words in ["ctrl", "ctrl-shift", "alt", "alt-shift"] {
                let held = held(words);
                let gpui = named(key, held.shift).map(|(text, kept)| Chord { mods: held.with_shift(kept), key: text });
                let model = Some(layout.delivered(position, held)).filter(|chord| !chord.key.is_empty());
                if gpui != model {
                    differ += &format!("{name}\t{}\t{words}\t{}\t{}\n", POSITIONS[position].1, shown(&gpui), shown(&model));
                }
            }
        }
    }
    assert!(differ == rows_of(MODEL_GAPS), "the presses where GPUI and the model differ are now:\n{differ}");
}

/// The chords of the Windows table with a sign or a digit and Control or Alt, in the table's order, once each.
fn table_chords() -> Vec<Chord> {
    let mut chords: Vec<Chord> = Vec::new();
    for entry in ENTRIES {
        if let Plan::Keys(binds) = &entry.plan {
            for bind in *binds {
                for text in bind.chords {
                    let chord = chord(text);
                    if chord.is_char_key() && !chord.key.chars().all(|c| c.is_ascii_alphabetic()) && (chord.mods.ctrl || chord.mods.alt) && !chords.contains(&chord) {
                        chords.push(chord);
                    }
                }
            }
        }
    }
    chords
}

/// The twins that the keymap binds beside each chord of the table with a sign (`windows_twins_of`), as `layout, chord, twins in the order they are bound`, on the layouts as this Windows has them.
const WINDOWS_TWINS: &str = r##"
US	ctrl-shift-\	ctrl-|
US	ctrl-shift-]	ctrl-}
US	ctrl-shift-[	ctrl-{
US	ctrl-shift-,	ctrl-<
US	ctrl-shift-.	ctrl->
US	alt-shift-]	alt-}
US	alt-shift-[	alt-{
US	alt-shift-=	alt-+
US	alt-shift-+	alt-+
US	alt-shift--	alt-_
US	alt-shift-0	alt-)
US	alt-shift-,	alt-<
US	ctrl-shift-/	ctrl-?
French AZERTY	ctrl-shift-\	ctrl-µ
French AZERTY	ctrl-shift-]	ctrl-£
French AZERTY	ctrl-shift-[	ctrl-¨
French AZERTY	ctrl-shift-,	ctrl-?; ctrl-.
French AZERTY	ctrl-shift-.	ctrl-/
French AZERTY	alt-shift-]	alt-£
French AZERTY	alt-shift-[	alt-¨
French AZERTY	ctrl--	ctrl-)
French AZERTY	ctrl-0	ctrl-à
French AZERTY	alt-shift-=	alt-+
French AZERTY	alt-shift-+	alt-+
French AZERTY	alt-shift--	alt-6; alt-°
French AZERTY	alt-shift-0	alt-0
French AZERTY	ctrl-,	ctrl-;
French AZERTY	alt-shift-,	alt-?; alt-.
French AZERTY	ctrl-shift-/	ctrl-§
French AZERTY	ctrl-1	ctrl-&
French AZERTY	ctrl-2	ctrl-é
French AZERTY	ctrl-3	ctrl-"
French AZERTY	ctrl-4	ctrl-'
French AZERTY	ctrl-5	ctrl-(
French AZERTY	ctrl-6	ctrl--
French AZERTY	ctrl-7	ctrl-è
French AZERTY	ctrl-8	ctrl-_
French AZERTY	ctrl-9	ctrl-ç
Turkish Q	ctrl-shift-\	ctrl-;
Turkish Q	ctrl-shift-]	ctrl-Ü
Turkish Q	ctrl-shift-[	ctrl-Ğ
Turkish Q	ctrl-shift-,	ctrl-;; ctrl-Ö
Turkish Q	ctrl-shift-.	ctrl-:; ctrl-Ç
Turkish Q	alt-shift-]	alt-Ü
Turkish Q	alt-shift-[	alt-Ğ
Turkish Q	ctrl-=	ctrl--
Turkish Q	ctrl-+	ctrl-_
Turkish Q	ctrl--	ctrl-*
Turkish Q	alt-shift-=	alt-_
Turkish Q	alt-shift-+	alt-_
Turkish Q	alt-shift--	alt-_; alt-?
Turkish Q	alt-shift-0	alt-=
Turkish Q	ctrl-,	ctrl-ö
Turkish Q	alt-shift-,	alt-;; alt-Ö
Turkish Q	ctrl-shift-/	ctrl-:
Turkish Q	ctrl-;	ctrl-ş
Russian	ctrl-shift-\	ctrl-/
Russian	ctrl-shift-]	ctrl-Ъ
Russian	ctrl-shift-[	ctrl-Х
Russian	ctrl-shift-,	ctrl-Б
Russian	ctrl-shift-.	ctrl-,; ctrl-Ю
Russian	alt-shift-]	alt-Ъ
Russian	alt-shift-[	alt-Х
Russian	alt-shift-=	alt-+
Russian	alt-shift-+	alt-+
Russian	alt-shift--	alt-_
Russian	alt-shift-0	alt-)
Russian	ctrl-,	ctrl-б
Russian	alt-shift-,	alt-Б
Russian	ctrl-shift-/	ctrl-,
Russian	ctrl-;	ctrl-ж
German QWERTZ	ctrl-shift-\	ctrl-'
German QWERTZ	ctrl-shift-]	ctrl-*
German QWERTZ	ctrl-shift-[	ctrl-Ü
German QWERTZ	ctrl-shift-,	ctrl-;
German QWERTZ	ctrl-shift-.	ctrl-:
German QWERTZ	alt-shift-]	alt-*
German QWERTZ	alt-shift-[	alt-Ü
German QWERTZ	ctrl-=	ctrl-´
German QWERTZ	ctrl-+	ctrl-`
German QWERTZ	ctrl--	ctrl-ß
German QWERTZ	alt-shift-=	alt-`
German QWERTZ	alt-shift-+	alt-*; alt-`
German QWERTZ	alt-shift--	alt-_; alt-?
German QWERTZ	alt-shift-0	alt-=
German QWERTZ	alt-shift-,	alt-;
German QWERTZ	ctrl-shift-/	ctrl-_
German QWERTZ	ctrl-;	ctrl-ö
Dvorak	ctrl-shift-\	ctrl-|
Dvorak	ctrl-shift-]	ctrl-}; ctrl-+
Dvorak	ctrl-shift-[	ctrl-{; ctrl-?
Dvorak	ctrl-shift-,	ctrl-<
Dvorak	ctrl-shift-.	ctrl->
Dvorak	alt-shift-]	alt-}; alt-+
Dvorak	alt-shift-[	alt-{; alt-?
Dvorak	ctrl-=	ctrl-]
Dvorak	ctrl-+	ctrl-}
Dvorak	ctrl--	ctrl-[
Dvorak	alt-shift-=	alt-+; alt-}
Dvorak	alt-shift-+	alt-}
Dvorak	alt-shift--	alt-_; alt-{
Dvorak	alt-shift-0	alt-)
Dvorak	alt-shift-,	alt-<
Dvorak	ctrl-shift-/	ctrl-?
Colemak	ctrl-shift-\	ctrl-|
Colemak	ctrl-shift-]	ctrl-}
Colemak	ctrl-shift-[	ctrl-{
Colemak	ctrl-shift-,	ctrl-<
Colemak	ctrl-shift-.	ctrl->
Colemak	alt-shift-]	alt-}
Colemak	alt-shift-[	alt-{
Colemak	alt-shift-=	alt-+
Colemak	alt-shift-+	alt-+
Colemak	alt-shift--	alt-_
Colemak	alt-shift-0	alt-)
Colemak	alt-shift-,	alt-<
Colemak	ctrl-shift-/	ctrl-?
Greek	ctrl-shift-\	ctrl-|
Greek	ctrl-shift-]	ctrl-}
Greek	ctrl-shift-[	ctrl-{
Greek	ctrl-shift-,	ctrl-<
Greek	ctrl-shift-.	ctrl->
Greek	alt-shift-]	alt-}
Greek	alt-shift-[	alt-{
Greek	alt-shift-=	alt-+
Greek	alt-shift-+	alt-+
Greek	alt-shift--	alt-_
Greek	alt-shift-0	alt-)
Greek	alt-shift-,	alt-<
Greek	ctrl-shift-/	ctrl-?
Greek	ctrl-;	ctrl-΄
Hebrew	ctrl-shift-\	ctrl-|
Hebrew	ctrl-shift-]	ctrl-}; ctrl-{
Hebrew	ctrl-shift-[	ctrl-{; ctrl-}
Hebrew	ctrl-shift-,	ctrl-"; ctrl->
Hebrew	ctrl-shift-.	ctrl-?; ctrl-<
Hebrew	alt-shift-]	alt-}; alt-{
Hebrew	alt-shift-[	alt-{; alt-}
Hebrew	alt-shift-=	alt-+
Hebrew	alt-shift-+	alt-+
Hebrew	alt-shift--	alt-_
Hebrew	alt-shift-0	alt-(
Hebrew	ctrl-,	ctrl-ת
Hebrew	alt-shift-,	alt-"; alt->
Hebrew	ctrl-shift-/	ctrl-?
Hebrew	ctrl-;	ctrl-ף
"##;

#[test]
fn the_twins_of_the_windows_table_on_the_nine_are_the_pinned_ones_and_no_chord_is_left_with_no_key() {
    let chords = table_chords();
    assert_eq!(chords.len(), 28, "the table has 28 chords with a sign or a digit and Control or Alt (`win_layout_tests` counts the same): {chords:?}");
    let mut rows = String::new();
    let mut names = Vec::new();
    for (name, _, keys) in present() {
        names.push(name);
        let layout = model(keys);
        let mut stranded: Vec<String> = Vec::new();
        for chord in &chords {
            let twins = layout.twins_of(chord);
            if !twins.is_empty() {
                rows += &format!("{name}\t{}\t{}\n", chord.unparse(), twins.iter().map(Chord::unparse).collect::<Vec<_>>().join("; "));
            }
            let mut tries = vec![chord.mods];
            if !chord.mods.shift {
                tries.push(chord.mods.with_shift(true));
            }
            let reached = tries.iter().any(|mods| (0..POSITIONS.len()).any(|position| {
                let arrived = layout.delivered(position, *mods);
                arrived == *chord || twins.contains(&arrived)
            }));
            if !reached {
                stranded.push(chord.unparse());
            }
        }
        assert!(stranded.is_empty(), "{name}: no key makes {stranded:?}");
    }
    let pinned: String = WINDOWS_TWINS.lines().filter(|row| names.contains(&row.split('\t').next().unwrap_or_default())).map(|row| format!("{row}\n")).collect();
    assert!(rows == pinned, "the twins of the table are now:\n{rows}");
}

const OLD_KEYS: &str = include_str!("old_keys.txt");
const GOLDEN: &str = include_str!("audit_golden.txt");

/// The chords of the old keymap that have a character key and Command or Control, each once, in the order of the text: what the golden audit asks of every layout.
fn old_chords() -> Vec<Chord> {
    let mut out: Vec<Chord> = Vec::new();
    for line in OLD_KEYS.lines() {
        let Some(chord) = line.split('\t').next().and_then(Chord::parse) else { continue };
        if chord.is_char_key() && chord.is_command_chord() && !out.contains(&chord) {
            out.push(chord);
        }
    }
    out
}

/// What the golden says of a chord on a layout: `shift`, or `twin ` and the chord; nothing where it is fired as written.
fn golden_said(name: &str, chord: &Chord) -> Option<&'static str> {
    let text = chord.unparse();
    GOLDEN.lines().find_map(|line| {
        let mut cells = line.split('\t');
        let (who, what, said) = (cells.next()?, cells.next()?, cells.next()?);
        (who == name && what == text).then_some(said)
    })
}

/// The chords of the old keymap where this Windows and the golden do not say the same, one row each as `layout, the golden's chord, what Windows says (how the chord with Control for Command is reached, and
/// its twins), what the golden says`. The golden says what it says of a Mac and its layouts of those names, so a row here is not a fault of either; they are the three differences at the top of this file.
const GOLDEN_DIFFERS: &str = r##"
French AZERTY	cmd-shift-]	no + twin ctrl-£	twin cmd-*
French AZERTY	cmd-shift-\	no + twin ctrl-µ	twin cmd-£
French AZERTY	ctrl-shift-.	no + twin ctrl-/	twin ctrl-.
French AZERTY	ctrl-shift-/	no + twin ctrl-§	twin ctrl-/
French AZERTY	alt-cmd-.	shift + twin ctrl-alt-:	twin alt-cmd-;
French AZERTY	cmd-6	shift + twin ctrl--	twin cmd-§
French AZERTY	cmd-8	shift + twin ctrl-_	twin cmd-!
Turkish Q	ctrl-cmd-=	shift + twin ctrl--	twin ctrl-cmd-.
Turkish Q	cmd-=	shift + twin ctrl--	twin cmd-.
Turkish Q	alt-cmd-=	shift + twin ctrl-alt--	twin alt-cmd-.
Turkish Q	ctrl-shift-/	no + twin ctrl-:	twin ctrl-?
Turkish Q	cmd-shift-'	no	twin cmd-I
Russian	cmd-shift-]	no + twin ctrl-Ъ	twin cmd-}
Russian	cmd-shift-[	no + twin ctrl-Х	twin cmd-{
Russian	cmd-shift-\	no + twin ctrl-/	twin cmd-|
Russian	cmd-]	no + twin ctrl-ъ	as written
Russian	cmd-[	no + twin ctrl-х	as written
Russian	ctrl-shift-,	no + twin ctrl-Б	twin ctrl-<
Russian	ctrl-shift-.	no + twin ctrl-,; ctrl-Ю	twin ctrl->
Russian	ctrl-cmd-]	no + twin ctrl-ъ	as written
Russian	ctrl-cmd-[	no + twin ctrl-х	as written
Russian	ctrl-shift-/	no + twin ctrl-,	twin ctrl-?
Russian	cmd-,	shift + twin ctrl-б	as written
Russian	cmd-shift-,	no + twin ctrl-Б	twin cmd-<
Russian	cmd-shift-'	no + twin ctrl-Э	twin cmd-"
Russian	cmd-;	shift + twin ctrl-ж	as written
Russian	alt-cmd-[	no + twin ctrl-alt-х	as written
Russian	alt-cmd-]	no + twin ctrl-alt-ъ	as written
German QWERTZ	cmd-shift-]	no + twin ctrl-*	twin cmd-Ä
German QWERTZ	cmd-shift-[	no + twin ctrl-Ü	twin cmd-Ö
German QWERTZ	cmd-shift-\	no + twin ctrl-'	twin cmd-^
German QWERTZ	cmd-]	no + twin ctrl-+	twin cmd-ä
German QWERTZ	cmd-[	no + twin ctrl-ü	twin cmd-ö
German QWERTZ	ctrl-cmd-]	no + twin ctrl-+	twin ctrl-cmd-ä
German QWERTZ	ctrl-cmd-[	no + twin ctrl-ü	twin ctrl-cmd-ö
German QWERTZ	ctrl-shift-/	no + twin ctrl-_	twin ctrl-?
German QWERTZ	cmd-shift-'	no + twin ctrl-Ä	twin cmd-`
German QWERTZ	cmd-;	shift + twin ctrl-ö	twin cmd-ü
German QWERTZ	alt-cmd-[	no + twin ctrl-alt-ü	twin alt-cmd-ö
German QWERTZ	alt-cmd-]	no + twin ctrl-alt-+	twin alt-cmd-ä
Greek	cmd-;	no + twin ctrl-΄	as written
Hebrew	ctrl-shift-,	no + twin ctrl-"; ctrl->	twin ctrl-<
Hebrew	ctrl-shift-.	no + twin ctrl-?; ctrl-<	twin ctrl->
Hebrew	cmd-shift-,	no + twin ctrl-"; ctrl->	twin cmd-<
"##;

#[test]
fn the_golden_audit_and_windows_say_the_same_of_every_chord_but_the_pinned_rows() {
    let mut rows = String::new();
    let mut agreed = 0;
    for (name, _, keys) in present() {
        let layout = model(keys);
        for old in old_chords() {
            let chord = pc(&old);
            let (reach, twins) = (layout.reach(&chord), layout.twins_of(&chord));
            let said = golden_said(name, &old);
            let agree = match said {
                None => reach == Reach::AsWritten,
                Some("shift") => reach == Reach::WithShift,
                Some(twin) => twin.strip_prefix("twin ").and_then(Chord::parse).is_some_and(|twin| twins.contains(&pc(&twin))),
            };
            if agree {
                agreed += 1;
                continue;
            }
            let ours = match reach {
                Reach::AsWritten => "as written",
                Reach::WithShift => "shift",
                Reach::No => "no",
            };
            let twins = if twins.is_empty() { String::new() } else { format!(" + twin {}", twins.iter().map(Chord::unparse).collect::<Vec<_>>().join("; ")) };
            rows += &format!("{name}\t{}\t{ours}{twins}\t{}\n", old.unparse(), said.unwrap_or("as written"));
        }
    }
    assert!(agreed > 0, "the golden and Windows agree on nothing: the audit is not reading the same chords");
    let names: Vec<&str> = present().map(|(name, ..)| name).collect();
    let pinned: String = GOLDEN_DIFFERS.lines().filter(|row| names.contains(&row.split('\t').next().unwrap_or_default())).map(|row| format!("{row}\n")).collect();
    assert!(rows == pinned, "the chords where Windows and the golden differ are now:\n{rows}");
}

/// One binding of the table on Windows, as the window binds it: the command, the context, the chord as written.
struct Own {
    id: &'static str,
    context: &'static str,
    chord: Chord,
}

fn own_bindings() -> Vec<Own> {
    let mut own = Vec::new();
    for entry in ENTRIES {
        if let Plan::Keys(binds) = &entry.plan {
            for bind in *binds {
                for text in bind.chords {
                    own.push(Own { id: entry.id, context: bind.context, chord: chord(text) });
                }
            }
        }
    }
    own
}

/// What the keymap does with the twins of the table on one layout, found from the table alone as `layout_keys::twins` does: the twins of the first round (each command's first) are bound before those of the
/// second, in the order of the table, and a twin is not bound when another binding of the context has the chord, as it is written or as a twin that came first. A row says the twin that is left out and the
/// command that has the chord there, or that a command has no key at all on the layout (no chord of it, own or twin, is made by any press).
fn left_out(name: &str, layout: &Layout) -> Vec<String> {
    let own = own_bindings();
    let wanted: Vec<Vec<Chord>> = own.iter().map(|one| layout.twins_of(&one.chord)).collect();
    let mut made: Vec<(usize, Chord)> = Vec::new();
    let mut rows = Vec::new();
    for round in 0..wanted.iter().map(Vec::len).max().unwrap_or(0) {
        for (index, twins) in wanted.iter().enumerate() {
            let Some(twin) = twins.get(round) else { continue };
            let one = &own[index];
            let holder = own
                .iter()
                .position(|other| other.chord == *twin && other.context == one.context)
                .or_else(|| made.iter().find(|(owner, chord)| chord == twin && own[*owner].context == one.context).map(|(owner, _)| *owner));
            match holder {
                None => made.push((index, twin.clone())),
                Some(holder) if own[holder].id == one.id => {}
                Some(holder) => rows.push(format!("{name}: {} -> {} in {:?}: {} runs {} there", one.chord.unparse(), one.id, one.context, twin.unparse(), own[holder].id)),
            }
        }
    }
    let mut seen: Vec<(&str, &str)> = Vec::new();
    for one in &own {
        if seen.contains(&(one.id, one.context)) {
            continue;
        }
        seen.push((one.id, one.context));
        let chords = own.iter().filter(|other| other.id == one.id && other.context == one.context).map(|other| other.chord.clone());
        let twins = made.iter().filter(|(owner, _)| own[*owner].id == one.id && own[*owner].context == one.context).map(|(_, twin)| twin.clone());
        // A key that is no character key (an arrow, Home, F4) is on every layout, and `reach` has only the character keys to ask.
        if !chords.chain(twins).any(|chord| !chord.is_char_key() || layout.reach(&chord) != Reach::No) {
            rows.push(format!("{name}: {} in {:?} has no key", one.id, one.context));
        }
    }
    rows
}

/// The twins that the keymap leaves out on the nine, and the commands left with no key, as `left_out` words them. The layouts of the fixtures have the same list in `app/win_layout_keys_tests.rs`
/// (`REFUSED`, with the actions' names), found there through the keymap itself; this is the table's own reading of it, for the nine, which has Turkish Q and Colemak as well.
const LEFT_OUT: &str = r##"
French AZERTY: ctrl-, -> open-settings in "Workspace": ctrl-; runs ask-on-the-side there
French AZERTY: ctrl-6 -> tab-6 in "Workspace": ctrl-- runs smaller-text there
Turkish Q: ctrl-shift-\ -> show-all-tabs in "Workspace": ctrl-; runs ask-on-the-side there
Turkish Q: ctrl-shift-, -> move-tab-left in "Workspace": ctrl-; runs ask-on-the-side there
Turkish Q: ctrl-= -> bigger-text in "Workspace": ctrl-- runs smaller-text there
Turkish Q: alt-shift-- -> smaller-interface in "Workspace": alt-_ runs bigger-interface there
Turkish Q: show-all-tabs in "Workspace" has no key
Russian: ctrl-shift-. -> move-tab-right in "Workspace": ctrl-, runs open-settings there
German QWERTZ: ctrl-shift-, -> move-tab-left in "Workspace": ctrl-; runs ask-on-the-side there
German QWERTZ: alt-shift-+ -> bigger-interface in "Workspace": alt-* runs next-computer there
German QWERTZ: move-tab-left in "Workspace" has no key
Dvorak: ctrl-+ -> bigger-text in "Workspace": ctrl-} runs next-pane there
Dvorak: alt-shift-+ -> bigger-interface in "Workspace": alt-} runs next-computer there
Dvorak: ctrl-shift-] -> next-pane in "Workspace": ctrl-+ runs bigger-text there
Dvorak: alt-shift-] -> next-computer in "Workspace": alt-+ runs bigger-interface there
Dvorak: alt-shift-= -> bigger-interface in "Workspace": alt-} runs next-computer there
Dvorak: alt-shift-- -> smaller-interface in "Workspace": alt-{ runs previous-computer there
Hebrew: ctrl-shift-] -> next-pane in "Workspace": ctrl-{ runs previous-pane there
Hebrew: ctrl-shift-[ -> previous-pane in "Workspace": ctrl-} runs next-pane there
Hebrew: alt-shift-] -> next-computer in "Workspace": alt-{ runs previous-computer there
Hebrew: alt-shift-[ -> previous-computer in "Workspace": alt-} runs next-computer there
"##;

#[test]
fn the_twins_that_the_keymap_leaves_out_on_the_nine_are_the_pinned_ones() {
    let mut rows = String::new();
    let mut names = Vec::new();
    for (name, _, keys) in present() {
        names.push(name);
        for row in left_out(name, &model(keys)) {
            rows += &format!("{row}\n");
        }
    }
    let pinned: String = LEFT_OUT.lines().filter(|row| names.iter().any(|name| row.starts_with(&format!("{name}: ")))).map(|row| format!("{row}\n")).collect();
    assert!(rows == pinned, "the twins that are left out, and the commands with no key, are now:\n{rows}");
}
