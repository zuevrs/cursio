//! The keys that Windows keeps for itself, which no command of the window can be given. A press of one of them never reaches the window, or the system answers it when the window leaves
//! it alone (`windows::left_to_the_system`), so a command that was given it would not run, or would take from every pane a key that Windows gives every window. The Keyboard page and
//! the palette's `Set shortcut` refuse such a press and say why (`edit::hear`); the table binds none of them (`SYSTEM` in `windows_tests`). A Mac keeps other keys and says so in
//! `reserved`, where it is a note and not a refusal, for the person may have turned the shortcut off there.

use super::chord::Mods;

/// Why the system keeps this press, in a sentence that fits the well of the palette, or none when the window may have it as a shortcut. `pc` is whether the window is a PC's: a Mac has none of
/// these keys.
pub fn why(pc: bool, key: &str, mods: Mods) -> Option<&'static str> {
    if !pc {
        return None;
    }
    // The Windows key is the system's with everything pressed with it: the keyboard language, the lock, the desktop, the emoji panel.
    if mods.cmd {
        return Some(if key == "space" { tr!("Windows switches the language with Win+Space") } else { tr!("Windows keeps the Windows key for itself") });
    }
    let (ctrl, alt, shift) = (mods.ctrl, mods.alt, mods.shift);
    match key {
        "tab" if alt => Some(tr!("Windows switches windows with Alt+Tab")),
        "delete" if ctrl && alt => Some(tr!("Windows keeps Ctrl+Alt+Del for itself")),
        "escape" if ctrl && shift && !alt => Some(tr!("Windows shows its list of running programs with Ctrl+Shift+Esc")),
        "escape" if alt && !ctrl && !shift => Some(tr!("Windows goes to the next window with Alt+Esc")),
        "escape" if ctrl && !alt && !shift => Some(tr!("Windows opens the Start menu with Ctrl+Esc")),
        "f4" if alt && !ctrl && !shift => Some(tr!("Windows closes the window with Alt+F4")),
        "space" if alt && !ctrl && !shift => Some(tr!("Windows opens the window menu with Alt+Space")),
        _ => None,
    }
}
