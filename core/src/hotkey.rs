//! The shortcut that brings the window from anywhere, as it is written in the
//! config (`ctrl-alt-w`), and the calls that make it global: the Mac's own
//! (`carbon`) and Windows' `RegisterHotKey` (`win32`, with its rules in `pc`).
//!
//! Keys are named by where they sit on a US keyboard, which is what the
//! system means by a key code: the shortcut is the same key under any
//! layout. The key that is W on a US keyboard is "ц" on a Russian one, and
//! `ctrl-alt-w` answers to it there too.

// What a PC asks of a key (the numbers of its keys, what a refusal says), tried with a recorder on every system; and the calls that are Windows'.
#[cfg(any(windows, test))]
mod pc;
#[cfg(windows)]
mod win32;

pub const CMD: u32 = 0x0100;
pub const SHIFT: u32 = 0x0200;
pub const ALT: u32 = 0x0800;
pub const CTRL: u32 = 0x1000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Hotkey {
    /// The system's virtual key code.
    pub code: u32,
    /// Carbon's modifier bits.
    pub modifiers: u32,
}

/// The name in the config, the key code, and how the key is written.
const KEYS: &[(&str, u32, &str)] = &[
    ("a", 0x00, "A"),
    ("s", 0x01, "S"),
    ("d", 0x02, "D"),
    ("f", 0x03, "F"),
    ("h", 0x04, "H"),
    ("g", 0x05, "G"),
    ("z", 0x06, "Z"),
    ("x", 0x07, "X"),
    ("c", 0x08, "C"),
    ("v", 0x09, "V"),
    ("b", 0x0B, "B"),
    ("q", 0x0C, "Q"),
    ("w", 0x0D, "W"),
    ("e", 0x0E, "E"),
    ("r", 0x0F, "R"),
    ("y", 0x10, "Y"),
    ("t", 0x11, "T"),
    ("1", 0x12, "1"),
    ("2", 0x13, "2"),
    ("3", 0x14, "3"),
    ("4", 0x15, "4"),
    ("6", 0x16, "6"),
    ("5", 0x17, "5"),
    ("=", 0x18, "="),
    ("9", 0x19, "9"),
    ("7", 0x1A, "7"),
    ("minus", 0x1B, "-"),
    ("8", 0x1C, "8"),
    ("0", 0x1D, "0"),
    ("]", 0x1E, "]"),
    ("o", 0x1F, "O"),
    ("u", 0x20, "U"),
    ("[", 0x21, "["),
    ("i", 0x22, "I"),
    ("p", 0x23, "P"),
    ("return", 0x24, "↩"),
    ("l", 0x25, "L"),
    ("j", 0x26, "J"),
    ("'", 0x27, "'"),
    ("k", 0x28, "K"),
    (";", 0x29, ";"),
    ("\\", 0x2A, "\\"),
    (",", 0x2B, ","),
    ("/", 0x2C, "/"),
    ("n", 0x2D, "N"),
    ("m", 0x2E, "M"),
    (".", 0x2F, "."),
    ("tab", 0x30, "⇥"),
    ("space", 0x31, tr_const!("Space")),
    ("`", 0x32, "`"),
    ("backspace", 0x33, "⌫"),
    ("escape", 0x35, "⎋"),
    ("f1", 0x7A, "F1"),
    ("f2", 0x78, "F2"),
    ("f3", 0x63, "F3"),
    ("f4", 0x76, "F4"),
    ("f5", 0x60, "F5"),
    ("f6", 0x61, "F6"),
    ("f7", 0x62, "F7"),
    ("f8", 0x64, "F8"),
    ("f9", 0x65, "F9"),
    ("f10", 0x6D, "F10"),
    ("f11", 0x67, "F11"),
    ("f12", 0x6F, "F12"),
    ("f13", 0x69, "F13"),
    ("f14", 0x6B, "F14"),
    ("f15", 0x71, "F15"),
    ("f16", 0x6A, "F16"),
    ("f17", 0x40, "F17"),
    ("f18", 0x4F, "F18"),
    ("f19", 0x50, "F19"),
    ("f20", 0x5A, "F20"),
    ("home", 0x73, "↖"),
    ("pageup", 0x74, "⇞"),
    ("delete", 0x75, "⌦"),
    ("end", 0x77, "↘"),
    ("pagedown", 0x79, "⇟"),
    ("left", 0x7B, "←"),
    ("right", 0x7C, "→"),
    ("down", 0x7D, "↓"),
    ("up", 0x7E, "↑"),
];

/// Other names for the same keys.
const ALIASES: &[(&str, &str)] = &[
    ("enter", "return"),
    ("esc", "escape"),
    ("backtick", "`"),
    ("grave", "`"),
    ("equal", "="),
    ("equals", "="),
    ("comma", ","),
    ("period", "."),
    ("dot", "."),
    ("slash", "/"),
    ("backslash", "\\"),
    ("semicolon", ";"),
    ("quote", "'"),
    ("lbracket", "["),
    ("rbracket", "]"),
    ("del", "delete"),
    ("forwarddelete", "delete"),
    ("bksp", "backspace"),
    ("pgup", "pageup"),
    ("pgdn", "pagedown"),
];

fn modifier(word: &str) -> Option<u32> {
    match word {
        "ctrl" | "control" => Some(CTRL),
        "alt" | "option" | "opt" => Some(ALT),
        "shift" => Some(SHIFT),
        "cmd" | "command" | "super" | "meta" => Some(CMD),
        _ => None,
    }
}

/// Reads `ctrl-alt-w`, `cmd-shift-space`, `f12`.
pub fn parse(spec: &str) -> Result<Hotkey, String> {
    let words: Vec<String> = spec
        .split(['-', '+'])
        .map(|word| word.trim().to_lowercase())
        .collect();
    let (key, held) = words.split_last().expect("split gives at least one piece");
    if key.is_empty() {
        return Err(if spec.trim().is_empty() {
            tr!("no key is given").to_string()
        } else {
            tr_f!("`{spec}` ends without a key (a minus sign is written `minus`)", spec = spec)
        });
    }
    let name = ALIASES
        .iter()
        .find(|(alias, _)| alias == key)
        .map_or(key.as_str(), |(_, name)| name);
    let Some(&(_, code, _)) = KEYS.iter().find(|(known, ..)| *known == name) else {
        return Err(tr_f!("`{key}` is not a key Cursio knows", key = key));
    };
    let mut modifiers = 0;
    for word in held {
        match modifier(word) {
            Some(bit) => modifiers |= bit,
            None => {
                return Err(tr_f!(
                    "`{word}` is not a modifier (ctrl, alt, shift or cmd)", word = word
                ));
            }
        }
    }
    let function_key = name.starts_with('f') && name.len() > 1 && name[1..].chars().all(|c| c.is_ascii_digit());
    // Shift alone only types capital letters, and alt alone special
    // characters: such a shortcut would take them from every program.
    // Option and Space is the one that launchers have always had (what it types is a space that does not break
    // the line), and it is let through: no other key with option alone is.
    let launcher = name == "space" && modifiers == ALT;
    if modifiers & (CMD | CTRL) == 0 && !function_key && !launcher {
        return Err(tr_f!(
            "`{spec}` would take ordinary typing from every program; add ctrl or cmd", spec = spec
        ));
    }
    Ok(Hotkey { code, modifiers })
}

/// The name a key has in the config, for what a key press says it is: `i`,
/// `space`, `f5`. A letter of the Russian layout is the key that sits where the
/// Latin letter does on a US keyboard, which is how keys are named here.
pub fn key_name(key: &str) -> Option<String> {
    let lower = key.to_lowercase();
    let name = match lower.as_str() {
        "enter" => "return",
        "-" => "minus",
        other => other,
    };
    if KEYS.iter().any(|(known, ..)| *known == name) {
        return Some(name.to_string());
    }
    let mut chars = name.chars();
    let (Some(letter), None) = (chars.next(), chars.next()) else {
        return None;
    };
    // The one table of the Russian layout, which the search and the key code read alike (`fuzzy::layout`).
    let latin = crate::fuzzy::layout::english_key(letter)?;
    KEYS.iter().find(|(known, ..)| known.chars().eq(std::iter::once(latin))).map(|(known, ..)| known.to_string())
}

/// What is written in the config for a key that was pressed with these
/// modifiers: `ctrl-alt-i`. Or why it cannot be a shortcut.
pub fn spec_for(key: &str, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Result<String, String> {
    let Some(name) = key_name(key) else {
        return Err(tr!("That key cannot be a shortcut").to_string());
    };
    spec_named(&name, ctrl, alt, shift, cmd)
}

/// The shortcut that a key by its name and the modifiers held make, written for the config, or why it cannot be one.
fn spec_named(name: &str, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Result<String, String> {
    let mut spec = String::new();
    for (held, word) in [(ctrl, "ctrl"), (alt, "alt"), (shift, "shift"), (cmd, "cmd")] {
        if held {
            spec.push_str(word);
            spec.push('-');
        }
    }
    spec.push_str(name);
    match parse(&spec) {
        Ok(_) => Ok(spec),
        // A PC has no Command: Control is the key to hold there (the Windows key is the system's, and few of its chords are free).
        Err(_) if crate::os_words::windows_keys() => Err(tr!("Hold Ctrl with the key, so that typing is left alone").to_string()),
        Err(_) => Err(tr!("Hold \u{2303} or \u{2318} with the key, so that typing is left alone").to_string()),
    }
}

/// A key press as the keyboard sent it: where the key sits (the system's key code, which is what a shortcut here is) and the modifiers that
/// were held, and nothing of the character the key made under the layout in use.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Press {
    /// The system's virtual key code.
    pub code: u32,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub cmd: bool,
}

/// `spec_for` for a key that is told by where it sits and not by the character it made (b314). A character names the key only on the layout it
/// was typed on: Ctrl+Shift+2 on a Turkish keyboard is told by GPUI as `ctrl-'`, which is the key of the quote, and the key of `w` on a Dvorak
/// keyboard types a comma. The key code is the same under every layout, and it is what the system is asked to listen for.
pub fn spec_for_press(press: Press) -> Result<String, String> {
    let Some(&(name, ..)) = KEYS.iter().find(|(_, code, _)| *code == press.code) else {
        return Err(tr!("That key cannot be a shortcut").to_string());
    };
    spec_named(name, press.ctrl, press.alt, press.shift, press.cmd)
}

/// The key press that the app is handling now, by where the key sits and the modifiers that are held. `None` where there is none to ask
/// (off the main thread, a test, a press that came from a script, an event in hand that is not a key going down), and the caller goes by
/// the character then.
#[cfg(target_os = "macos")]
pub fn press_in_hand() -> Option<Press> {
    use objc2::MainThreadMarker;
    use objc2_app_kit::{NSApplication, NSEventModifierFlags, NSEventType};
    let mtm = MainThreadMarker::new()?;
    let event = NSApplication::sharedApplication(mtm).currentEvent()?;
    if event.r#type() != NSEventType::KeyDown {
        return None;
    }
    let flags = event.modifierFlags();
    Some(Press {
        code: u32::from(event.keyCode()),
        ctrl: flags.contains(NSEventModifierFlags::Control),
        alt: flags.contains(NSEventModifierFlags::Option),
        shift: flags.contains(NSEventModifierFlags::Shift),
        cmd: flags.contains(NSEventModifierFlags::Command),
    })
}

/// The same on a PC: the keys that are down in the input state of the thread that handles the press (`win32::keys_down`) say where the key sits, whatever the layout made of it
/// (the key that types `.` on the Russian layout is the key of the `/`, and GPUI tells the character), as the key code of the event does on a Mac. `None` where no key is down
/// or more than one is, and the caller goes by the character then (`pc::press_from`).
#[cfg(windows)]
pub fn press_in_hand() -> Option<Press> {
    pc::press_from(&win32::keys_down())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn press_in_hand() -> Option<Press> {
    None
}

/// What the recorder of a shortcut writes for the key that was pressed: by where the key sits when the system says so (`press_in_hand`), else by
/// the character GPUI told (`spec_for`).
pub fn spec_for_pressed(key: &str, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Result<String, String> {
    spec_from(press_in_hand(), key, ctrl, alt, shift, cmd)
}

/// The press the system gave when its key has a place in the table; the character otherwise. A key of the keypad has no code in the table and is
/// told by its character, as it always was, so that nothing is refused that was taken before.
fn spec_from(press: Option<Press>, key: &str, ctrl: bool, alt: bool, shift: bool, cmd: bool) -> Result<String, String> {
    match press {
        Some(press) if KEYS.iter().any(|(_, code, _)| *code == press.code) => spec_for_press(press),
        _ => spec_for(key, ctrl, alt, shift, cmd),
    }
}

/// The word that a PC writes for a key of the table: its name where the Mac's mark would mean nothing to a PC's keyboard (Enter, not ↩), and the label of the table for the rest.
/// The names are the caps as a PC's keyboard prints them, the same in every language (a Russian Windows says `Ctrl+Del`), and words like `Delete` and `Up` are also buttons of
/// the window, which a row of the table for the button would change with the key: they are not asked of the table. The label of `Space` is, which a Russian keyboard prints in Russian.
fn pc_label(name: &'static str, label: &'static str) -> &'static str {
    match name {
        "return" => "Enter",
        "tab" => "Tab",
        "backspace" => "Backspace",
        "escape" => "Esc",
        "home" => "Home",
        "pageup" => "Page Up",
        "delete" => "Delete",
        "end" => "End",
        "pagedown" => "Page Down",
        "left" => "Left",
        "right" => "Right",
        "down" => "Down",
        "up" => "Up",
        _ => tr!(label),
    }
}

impl Hotkey {
    /// How it is written where the window is: on a Mac ⌃⌥W, and on a PC as a PC says its keys, `Ctrl+Alt+W`.
    pub fn describe(&self) -> String {
        if crate::os_words::windows_keys() {
            return self.describe_as_a_pc();
        }
        let mut out = String::new();
        for (bit, glyph) in [(CTRL, '⌃'), (ALT, '⌥'), (SHIFT, '⇧'), (CMD, '⌘')] {
            if self.modifiers & bit != 0 {
                out.push(glyph);
            }
        }
        let label = KEYS
            .iter()
            .find(|(_, code, _)| *code == self.code)
            .map_or("?", |(_, _, label)| label);
        out.push_str(tr!(label));
        out
    }

    /// How a PC writes it: the keys held and the key, joined by plus signs, the Windows key as `Win`.
    fn describe_as_a_pc(&self) -> String {
        let mut out = String::new();
        for (bit, word) in [(CTRL, "Ctrl"), (ALT, "Alt"), (SHIFT, "Shift"), (CMD, "Win")] {
            if self.modifiers & bit != 0 {
                out.push_str(word);
                out.push('+');
            }
        }
        let key = KEYS.iter().find(|(_, code, _)| *code == self.code).map_or("?", |(name, _, label)| pc_label(name, label));
        out.push_str(key);
        out
    }

    /// The key as a menu shows it next to an item, when it can be one
    /// character: `w`.
    #[cfg(any(not(windows), test))]
    pub fn menu_key(&self) -> Option<char> {
        let (name, ..) = KEYS.iter().find(|(_, code, _)| *code == self.code)?;
        let mut chars = name.chars();
        let first = chars.next()?;
        (chars.next().is_none() && first != '\\').then_some(first)
    }
}

#[cfg(target_os = "macos")]
pub use carbon::{Registration, register};
#[cfg(windows)]
pub use win32::register;

/// Whether the system tells when a key that works from any program comes up (a registered key calls its callback with `false` then). A Mac does; Windows says nothing of it (`win32::register`:
/// the callback is only ever called with `true`), so a key that is to be held while a person talks can only be pressed once to begin and once to end there. A test draws the system as a Mac does,
/// as it does the keys, and says a PC's with `testkit::pc_keys::as_a_pc`.
pub fn reports_release() -> bool {
    !crate::os_words::windows_keys()
}

/// Only advertise a PC shortcut after RegisterHotKey accepted it.
#[cfg(windows)]
static TALK_REGISTERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(windows)]
pub fn talk_registered(held: bool) {
    TALK_REGISTERED.store(held, std::sync::atomic::Ordering::Release);
}

pub fn holds_the_talk_key() -> bool {
    if !crate::os_words::windows_keys() { return true }
    #[cfg(windows)]
    return TALK_REGISTERED.load(std::sync::atomic::Ordering::Acquire);
    #[cfg(not(windows))]
    false
}

/// Carbon may miss the last event if a modifier is released first. Read only
/// the registered chord while its press is live, independent of keyboard layout.
#[cfg(target_os = "macos")]
pub fn still_held(key: Hotkey) -> bool {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
        fn CGEventSourceFlagsState(state: i32) -> u64;
    }
    // SAFETY: combined session state (0) takes a virtual key code and returns values only.
    let (down, flags) = unsafe { (CGEventSourceKeyState(0, key.code as u16), CGEventSourceFlagsState(0)) };
    down && [(SHIFT, 17), (CTRL, 18), (ALT, 19), (CMD, 20)].into_iter()
        .all(|(bit, shift)| key.modifiers & bit == 0 || flags & (1_u64 << shift) != 0)
}

/// Which of the shortcuts Cursio has registered is meant. The system is told
/// apart by these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// Show or hide the window.
    Window = 1,
    /// Dictate.
    Voice = 2,
    /// The card of the agent that wants the user most.
    Rail = 3,
    /// A frame drawn round something on the screen.
    Region = 4,
    /// The agent that has waited for the user longest.
    NextWaiting = 5,
    /// The quick-entry bar.
    QuickEntry = 6,
    /// The card of the first tile of the rail, and so on to the ninth: one slot for each, because a callback is told nothing of which key it is.
    Tile1 = 7,
    Tile2 = 8,
    Tile3 = 9,
    Tile4 = 10,
    Tile5 = 11,
    Tile6 = 12,
    Tile7 = 13,
    Tile8 = 14,
    Tile9 = 15,
    /// A picture of the window in front, of any app, onto the line of the Thread that has the focus (`[capture]`, b2604).
    Capture = 16,
    /// The quick terminal: ONE terminal in a panel over any app (`[quick_terminal]`).
    QuickTerminal = 17,
    ShareAndTalk = 18,
}

/// Every slot, in the order of their numbers: what a registration list and a test can walk through.
pub const SLOTS: [Slot; 18] = [
    Slot::Window,
    Slot::Voice,
    Slot::Rail,
    Slot::Region,
    Slot::NextWaiting,
    Slot::QuickEntry,
    Slot::Tile1,
    Slot::Tile2,
    Slot::Tile3,
    Slot::Tile4,
    Slot::Tile5,
    Slot::Tile6,
    Slot::Tile7,
    Slot::Tile8,
    Slot::Tile9,
    Slot::Capture,
    Slot::QuickTerminal,
    Slot::ShareAndTalk,
];

#[cfg(any(not(windows), test))]
impl Slot {
    /// The slot of the `number`th tile of the rail (counting from 1), where it has a key: the first nine do.
    pub fn tile(number: usize) -> Option<Slot> {
        const TILES: [Slot; 9] = [
            Slot::Tile1,
            Slot::Tile2,
            Slot::Tile3,
            Slot::Tile4,
            Slot::Tile5,
            Slot::Tile6,
            Slot::Tile7,
            Slot::Tile8,
            Slot::Tile9,
        ];
        TILES.get(number.checked_sub(1)?).copied()
    }
}

/// Puts the handler of the system's hot-key events in place with `install`, unless an earlier call did, and says what that call answered: 0 when it worked or was done already. What `installed`
/// remembers is that it WORKED. A `Once` is spent by a call that failed, so the next key was registered with the system while nothing listened for it, and the key was taken from every other
/// program and did nothing when it was pressed (b4601).
#[cfg(any(target_os = "macos", test))]
fn install_until_it_works(installed: &std::sync::Mutex<bool>, install: impl FnOnce() -> i32) -> i32 {
    let mut done = installed.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    if *done {
        return 0;
    }
    let failure = install();
    *done = failure == 0;
    failure
}

/// The system's own way to listen for a key everywhere. It needs no
/// permission: the system tells us only about these combinations.
#[cfg(target_os = "macos")]
mod carbon {
    use super::{Hotkey, Slot};
    use std::ffi::c_void;
    use std::sync::Mutex;

    #[repr(C)]
    struct EventTypeSpec {
        event_class: u32,
        event_kind: u32,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct EventHotKeyId {
        signature: u32,
        id: u32,
    }

    type Handler = extern "C" fn(next: *mut c_void, event: *mut c_void, user: *mut c_void) -> i32;

    #[link(name = "Carbon", kind = "framework")]
    unsafe extern "C" {
        fn GetApplicationEventTarget() -> *mut c_void;
        fn InstallEventHandler(
            target: *mut c_void,
            handler: Handler,
            count: u32,
            types: *const EventTypeSpec,
            user: *mut c_void,
            out: *mut *mut c_void,
        ) -> i32;
        fn RegisterEventHotKey(
            code: u32,
            modifiers: u32,
            id: EventHotKeyId,
            target: *mut c_void,
            options: u32,
            out: *mut *mut c_void,
        ) -> i32;
        fn UnregisterEventHotKey(reference: *mut c_void) -> i32;
        fn GetEventKind(event: *mut c_void) -> u32;
        fn GetEventParameter(
            event: *mut c_void,
            name: u32,
            wanted: u32,
            actual: *mut u32,
            size: usize,
            actual_size: *mut usize,
            data: *mut c_void,
        ) -> i32;
    }

    /// 'keyb'
    const CLASS_KEYBOARD: u32 = 0x6B65_7962;
    const KIND_HOT_KEY_PRESSED: u32 = 5;
    const KIND_HOT_KEY_RELEASED: u32 = 6;
    /// '----', the direct parameter of an event.
    const PARAM_DIRECT: u32 = 0x2D2D_2D2D;
    /// 'hkid'
    const TYPE_HOT_KEY_ID: u32 = 0x686B_6964;
    /// 'Crsi'
    const SIGNATURE: u32 = 0x4372_7369;

    /// Whether the handler of the system's events is in place (`install_until_it_works`).
    static INSTALLED: Mutex<bool> = Mutex::new(false);
    type Callback = fn(bool);
    /// What to call for each slot: with `true` when its key goes down, and
    /// with `false` when it comes up.
    static CALLBACKS: Mutex<[Option<Callback>; super::SLOTS.len() + 1]> = Mutex::new([None; super::SLOTS.len() + 1]);

    extern "C" fn pressed(_next: *mut c_void, event: *mut c_void, _user: *mut c_void) -> i32 {
        let mut id = EventHotKeyId { signature: 0, id: 0 };
        // SAFETY: `id` is as large as the parameter asked for.
        let status = unsafe {
            GetEventParameter(
                event,
                PARAM_DIRECT,
                TYPE_HOT_KEY_ID,
                std::ptr::null_mut(),
                size_of::<EventHotKeyId>(),
                std::ptr::null_mut(),
                (&mut id as *mut EventHotKeyId).cast(),
            )
        };
        if status == 0 && id.signature == SIGNATURE {
            // SAFETY: the event is the one the system is handing over.
            let kind = unsafe { GetEventKind(event) };
            let callback = CALLBACKS
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner())
                .get(id.id as usize)
                .copied()
                .flatten();
            if let Some(callback) = callback {
                match kind {
                    KIND_HOT_KEY_PRESSED => callback(true),
                    KIND_HOT_KEY_RELEASED => callback(false),
                    _ => {}
                }
            }
        }
        // noErr: handled.
        0
    }

    /// A shortcut that is registered, until this is dropped.
    pub struct Registration {
        reference: *mut c_void,
    }

    impl Drop for Registration {
        fn drop(&mut self) {
            // SAFETY: the reference came from RegisterEventHotKey.
            unsafe {
                UnregisterEventHotKey(self.reference);
            }
        }
    }

    /// Asks the system to call `on_key` (on the main thread, from its event
    /// loop) whenever the combination goes down (with `true`) or comes up
    /// (with `false`), whoever has the keyboard.
    pub fn register(slot: Slot, hotkey: Hotkey, on_key: fn(bool)) -> Result<Registration, String> {
        CALLBACKS.lock().unwrap_or_else(|poisoned| poisoned.into_inner())[slot as usize] = Some(on_key);
        let failure = super::install_until_it_works(&INSTALLED, || {
            let specs = [
                EventTypeSpec {
                    event_class: CLASS_KEYBOARD,
                    event_kind: KIND_HOT_KEY_PRESSED,
                },
                EventTypeSpec {
                    event_class: CLASS_KEYBOARD,
                    event_kind: KIND_HOT_KEY_RELEASED,
                },
            ];
            // SAFETY: the handler is a plain function that lives forever.
            unsafe {
                InstallEventHandler(
                    GetApplicationEventTarget(),
                    pressed,
                    specs.len() as u32,
                    specs.as_ptr(),
                    std::ptr::null_mut(),
                    std::ptr::null_mut(),
                )
            }
        });
        if failure != 0 {
            return Err(tr_f!("the system would not listen for keys (error {failure})", failure = failure));
        }
        let mut reference: *mut c_void = std::ptr::null_mut();
        // SAFETY: the arguments are what the call documents.
        let status = unsafe {
            RegisterEventHotKey(
                hotkey.code,
                hotkey.modifiers,
                EventHotKeyId { signature: SIGNATURE, id: slot as u32 },
                GetApplicationEventTarget(),
                0,
                &mut reference,
            )
        };
        match status {
            0 if !reference.is_null() => Ok(Registration { reference }),
            -9878 => Err(tr!("another program already uses that shortcut").to_string()),
            other => Err(tr_f!("the system refused the shortcut (error {other})", other = other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_that_works_from_any_program_is_said_to_come_up_where_the_system_tells_it_and_not_where_it_does_not() {
        // A test draws the system as a Mac does, which tells when a registered key comes up.
        assert!(reports_release());
        // Windows tells of a registered key only when it goes down: a key that is held to talk is pressed to begin and pressed to end there.
        assert!(!crate::testkit::pc_keys::as_a_pc(reports_release));
        assert!(reports_release(), "and what a test says of a PC goes back with it");
    }

    #[test]
    fn a_pc_without_a_registration_advertises_no_talk_key() {
        assert!(holds_the_talk_key(), "a test draws the system as a Mac does, which holds the key of dictation");
        assert!(!crate::testkit::pc_keys::as_a_pc(holds_the_talk_key), "no system registration in this test");
        assert!(holds_the_talk_key(), "and what a test says of a PC goes back with it");
    }

    #[test]
    fn a_shortcut_is_modifiers_and_a_key() {
        assert_eq!(
            parse("ctrl-alt-w"),
            Ok(Hotkey { code: 0x0D, modifiers: CTRL | ALT })
        );
        assert_eq!(
            parse("Cmd+Shift+Space"),
            Ok(Hotkey { code: 0x31, modifiers: CMD | SHIFT })
        );
        // Modifiers have several names, in any order.
        assert_eq!(parse("option-control-w"), parse("ctrl-alt-w"));
        assert_eq!(parse("command-ctrl-enter").unwrap().code, 0x24);
    }

    #[test]
    fn a_key_that_was_pressed_is_named_as_the_config_names_it() {
        assert_eq!(spec_for("i", true, true, false, false), Ok("ctrl-alt-i".to_string()));
        assert_eq!(spec_for("space", false, false, true, true), Ok("shift-cmd-space".to_string()));
        assert_eq!(spec_for("enter", true, false, false, false), Ok("ctrl-return".to_string()));
        assert_eq!(spec_for("-", true, true, false, false), Ok("ctrl-alt-minus".to_string()));
        assert_eq!(spec_for("F5", false, false, false, false), Ok("f5".to_string()));
        // Whatever it is named, the config reads it back as the key it was.
        for key in ["i", ",", "space", "enter", "-", "f12", "left"] {
            let spec = spec_for(key, true, false, false, false).unwrap();
            assert!(parse(&spec).is_ok(), "{spec}");
        }
    }

    #[test]
    fn a_russian_letter_is_the_key_where_the_latin_one_sits() {
        assert_eq!(spec_for("ш", true, true, false, false), Ok("ctrl-alt-i".to_string()));
        assert_eq!(spec_for("с", true, true, false, false), Ok("ctrl-alt-c".to_string()));
        assert_eq!(spec_for("ё", true, false, false, false), Ok("ctrl-`".to_string()));
        assert_eq!(parse("ctrl-alt-i"), parse(&spec_for("ш", true, true, false, false).unwrap()));
        assert!(spec_for("щщ", true, false, false, false).is_err());
    }

    #[test]
    fn a_shortcut_that_would_take_typing_is_not_made() {
        assert!(spec_for("a", false, false, false, false).is_err());
        assert!(spec_for("a", false, true, true, false).is_err());
        assert!(spec_for("a", false, false, false, true).is_ok());
        assert!(spec_for("f5", false, false, false, false).is_ok());
    }

    #[test]
    fn punctuation_has_names_and_a_minus_is_not_a_separator() {
        assert_eq!(parse("ctrl-backtick").unwrap().code, 0x32);
        assert_eq!(parse("ctrl-`").unwrap().code, 0x32);
        assert_eq!(parse("ctrl-alt-minus").unwrap().code, 0x1B);
        assert_eq!(parse("ctrl-alt-semicolon").unwrap().code, 0x29);
        assert!(parse("ctrl--").is_err());
    }

    #[test]
    fn function_keys_need_no_modifier() {
        assert_eq!(parse("f12"), Ok(Hotkey { code: 0x6F, modifiers: 0 }));
        assert_eq!(parse("F5").unwrap().code, 0x60);
        assert!(parse("ctrl-f12").is_ok());
    }

    #[test]
    fn a_shortcut_that_would_take_typing_is_refused() {
        assert!(parse("w").unwrap_err().contains("ordinary typing"));
        assert!(parse("shift-w").is_err());
        assert!(parse("alt-w").is_err());
        assert!(parse("alt-shift-space").is_err());
        assert!(parse("ctrl-alt-w").is_ok());
        assert!(parse("cmd-w").is_ok());
    }

    #[test]
    fn what_is_wrong_is_said() {
        assert_eq!(parse(""), Err("no key is given".to_string()));
        assert!(parse("ctrl-").unwrap_err().contains("without a key"));
        assert!(parse("hyper-w").unwrap_err().contains("not a modifier"));
        assert!(parse("ctrl-alt-www").unwrap_err().contains("not a key"));
    }

    #[test]
    fn it_is_written_as_on_a_mac() {
        assert_eq!(parse("ctrl-alt-w").unwrap().describe(), "⌃⌥W");
        assert_eq!(parse("cmd-shift-space").unwrap().describe(), "⇧⌘Space");
        assert_eq!(parse("f12").unwrap().describe(), "F12");
        assert_eq!(parse("ctrl-alt-w").unwrap().menu_key(), Some('w'));
        assert_eq!(parse("ctrl-space").unwrap().menu_key(), None);
        assert_eq!(parse("ctrl-backslash").unwrap().menu_key(), None);
    }

    #[test]
    fn the_key_that_goes_to_the_agent_that_waits_longest_is_one_of_the_keys_and_has_a_place_of_its_own() {
        // The example the config file gives for it.
        assert_eq!(parse("ctrl-alt-n"), Ok(Hotkey { code: 0x2D, modifiers: CTRL | ALT }));
        // The system tells the keys apart by these numbers: none is used twice, and the callbacks have room for all. Mended to the NEW fact: the nine keys of the
        // rail's tiles (Ctrl-Opt-1 to 9) come after the six of the window, one slot each, so the quick-entry bar's is no longer the last.
        let numbers: Vec<usize> = SLOTS.iter().map(|slot| *slot as usize).collect();
        // Mended to the NEW fact (b2604): the key that takes a picture of the window in front comes after the nine of the tiles, one slot of its own, so the ninth tile's is no longer the last.
        // Mended to the NEW fact (the quick terminal): its key comes after the capture's, one slot of its own, so the capture's is no longer the last.
        // Share & Talk has its own slot after Quick Terminal.
        assert_eq!(numbers, [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18]);
        assert_eq!(Slot::QuickEntry as usize, 6, "the quick-entry bar's key is the last of the window's six");
        assert_eq!(Slot::Tile1 as usize, 7, "the tiles' keys begin right after them");
        assert_eq!(Slot::Tile9 as usize, SLOTS.len() - 3, "and the ninth is the last of the tiles");
        assert_eq!(Slot::Capture as usize, SLOTS.len() - 2, "and the key of the capture of the window in front comes after them");
        assert_eq!(Slot::QuickTerminal as usize, SLOTS.len() - 1);
        assert_eq!(Slot::ShareAndTalk as usize, SLOTS.len());
        for number in 1..=9 {
            assert_eq!(Slot::tile(number).map(|slot| slot as usize), Some(6 + number), "the key of tile {number} has the slot after the one of tile {}", number - 1);
        }
        assert_eq!(Slot::tile(0), None, "tiles are counted from 1");
        assert_eq!(Slot::tile(10), None, "and there is no key for a tenth");
    }

    #[test]
    fn the_quick_entry_key_is_ctrl_alt_q_and_no_other_shortcut_of_the_defaults_has_it() {
        // Mended to the NEW fact (b1929): a PC has no Quick Entry key at the start, so this reads the key that the switch of the Shortcuts page sets (`config::QUICK_KEY`), the default of every other system.
        let key = parse(crate::config::QUICK_KEY).unwrap();
        assert_eq!(key, Hotkey { code: 0x0C, modifiers: CTRL | ALT });
        assert_eq!(key.describe(), "⌃⌥Q");
        assert_eq!(key.menu_key(), Some('q'));
    }

    #[test]
    fn option_and_space_alone_is_the_launchers_key_and_is_allowed_while_other_option_keys_still_are_not() {
        assert_eq!(parse("opt-space"), Ok(Hotkey { code: 0x31, modifiers: ALT }));
        assert_eq!(spec_for("space", false, true, false, false), Ok("alt-space".to_string()));
        assert_eq!(parse("opt-space").unwrap().describe(), "⌥Space");
        // What it takes from typing is a space that does not break the line: no other key with Option alone is let go.
        assert!(parse("alt-w").is_err());
        assert!(parse("alt-return").is_err());
        assert!(parse("alt-shift-space").is_err());
        assert!(parse("shift-space").is_err());
        assert!(parse("space").is_err());
    }
}

/// The part that asks the system for keys, tried on the system (it needs no
/// window, and no permission).
#[cfg(all(test, target_os = "macos"))]
mod system {
    use super::*;

    fn nothing(_: bool) {}

    #[test]
    fn a_key_is_the_systems_until_it_is_let_go_of() {
        // F19 with three modifiers is a combination nobody has.
        let key = parse("ctrl-alt-shift-f19").unwrap();
        // A place with no connection to the system's event services (the sandbox of an agent has
        // none) is refused every key with this very error, and has nothing to try the keys on.
        // Any other refusal, of this key or another, is the test's to fail on.
        let first = match register(Slot::Window, key, nothing) {
            Err(refused) if refused == "the system refused the shortcut (error -9868)" => {
                let test = std::thread::current();
                println!("SKIPPED: {}: the system gives this program no keys here ({refused})", test.name().unwrap_or("a test"));
                return;
            }
            first => first.expect("the key is free"),
        };
        assert!(register(Slot::Rail, key, nothing).is_err(), "it is taken while the first holds it");
        drop(first);
        let again = register(Slot::Rail, key, nothing).expect("it is free again once it was let go of");
        // Another key is had at the same time.
        let other = parse("ctrl-alt-shift-f18").unwrap();
        let second = register(Slot::Voice, other, nothing).expect("another key is free");
        drop((again, second));
    }
}

#[cfg(test)]
mod press_tests;
#[cfg(test)]
mod russian_tests;
#[cfg(test)]
mod language_tests;
#[cfg(test)]
mod install_tests;
#[cfg(all(test, windows))]
mod key_place_tests;
#[cfg(test)]
mod key_down_tests;
