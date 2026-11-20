//! The icon of Cursio in the notification area of the taskbar: what a PC has where a Mac has the icon in the menu bar (`statusbar.rs`). A click on it brings the window back,
//! and its menu has two rows, `Show Cursio` and the one that ends the program. While it is up the close button of the window only sends the window away (`Shell::closing`), so the
//! programs in the panes keep running and the icon is the way back; it is there for as long as the process is, and no longer.
//!
//! What is decided here is tested on every system, with the system as a stand-in: what a message to the icon asks (`event_of`), the words and the commands of the menu (`ROWS`), and
//! when the icon is put on the bar, put back when Explorer makes the bar anew, and taken away (`Icon`, over a `Shelf` that a test replaces). The calls of Windows (`Shell_NotifyIconW`,
//! the window that gets the icon's messages, the menu) are `native`, on a thread of their own: the icon's messages go to a window of the thread that made it, and that thread must
//! not be the one that draws the window. The calls are declared by hand, as `os_taskbar` declares its own, so that no crate is added for them.

use crate::summon::Command;

/// The rows of the menu of the icon, top to bottom: the number that the menu gives back for a row, and what the row asks of the window.
pub(crate) const ROWS: [(u32, Command); 2] = [(1, Command::Show), (2, Command::Quit)];

/// The words of a row, as the system says them: the one that ends the program is `Exit` on Windows (`os_words::title_of`), as it is in the window's own menu.
#[cfg(windows)]
pub(crate) fn row_words(command: Command) -> &'static str {
    row_words_as(crate::os_words::windows_words(), command)
}

/// `row_words` for a system that is Windows (`windows`) or is not, so that one test says both.
pub(crate) fn row_words_as(windows: bool, command: Command) -> &'static str {
    match command {
        Command::Show => "Show Cursio",
        Command::Quit => crate::os_words::title_of_as(windows, "quit", "Quit Cursio"),
        _ => "",
    }
}

/// What a message that the system sent the icon asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Event {
    /// A click on the icon, or Enter or Space on it: the window comes back.
    Select,
    /// A right click, or the menu key: the menu opens at this place of the screen.
    Menu { x: i32, y: i32 },
}

/// The events of an icon of the version that tells them apart (`NOTIFYICON_VERSION_4`): the low word of `lparam` names it.
const NIN_SELECT: u32 = 0x0400;
const NIN_KEYSELECT: u32 = 0x0401;
const WM_CONTEXTMENU: u32 = 0x007B;

/// What the message to the icon (`wparam` and `lparam` as the system gave them) asks, or nothing for the many it sends that mean nothing to this program (the pointer moving over
/// the icon, a button going down). The place of a menu is in `wparam`, as two signed words: a screen to the left of the main one has a place below zero.
pub(crate) fn event_of(wparam: usize, lparam: isize) -> Option<Event> {
    match (lparam as usize & 0xFFFF) as u32 {
        NIN_SELECT | NIN_KEYSELECT => Some(Event::Select),
        WM_CONTEXTMENU => Some(Event::Menu { x: i32::from(wparam as u16 as i16), y: i32::from((wparam >> 16) as u16 as i16) }),
        _ => None,
    }
}

/// The bar that the icon is put on, so that a test can say what it answers.
pub(crate) trait Shelf {
    /// Puts the icon on the bar: why it could not be, in words, when it could not.
    fn add(&mut self) -> Result<(), String>;
    /// Takes it off.
    fn delete(&mut self);
}

/// The icon, and whether it is on the bar: put there, and not taken off since (a new bar that refused it is asked again, so it still is). It is taken off once, whoever asks and however
/// often, and an icon that was never put there is not taken off.
pub(crate) struct Icon<S: Shelf> {
    shelf: S,
    up: bool,
}

impl<S: Shelf> Icon<S> {
    pub(crate) fn new(shelf: S) -> Self {
        Icon { shelf, up: false }
    }

    /// Puts the icon on the bar, if it is not there.
    pub(crate) fn put(&mut self) -> Result<(), String> {
        if !self.up {
            self.shelf.add()?;
            self.up = true;
        }
        Ok(())
    }

    /// Explorer made the bar anew (the program that draws it was ended and started again, which it is when it crashes or when a person restarts it), and the new bar has none of the
    /// icons: ours goes back where it was. An icon that was not on the bar is not put there by it. A new bar that is not ready for the icon yet and says no is no reason to forget it: the icon is
    /// still this program's, asked for again at the next word of the bar and taken off at the end.
    pub(crate) fn taskbar_made_again(&mut self) {
        if self.up {
            let _ = self.shelf.add();
        }
    }

    /// Takes the icon off the bar. Windows leaves the icon of a program that has ended on the bar until the pointer passes over it, so this is asked for at the end and not left to it.
    pub(crate) fn take_down(&mut self) {
        if std::mem::take(&mut self.up) {
            self.shelf.delete();
        }
    }
}

impl<S: Shelf> Drop for Icon<S> {
    fn drop(&mut self) {
        self.take_down();
    }
}

#[cfg(windows)]
pub(crate) use native::Tray;

/// The calls of Windows. The icon is made on a thread of its own, with a window that is never shown (it is not a message-only window: those are not sent what Explorer sends every
/// window when it makes the bar anew); the menu is drawn there, and what a person chooses is handed to the program as a `Command` by the function that `Tray::start` was given.
#[cfg(windows)]
mod native {
    use super::{Event, Icon, ROWS, Shelf, event_of, row_words};
    use crate::summon::Command;
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::mpsc;
    use std::time::Duration;

    /// The message that the system sends the window for the icon, and the ones that the program sends it (`WM_APP` and after).
    const WM_TRAY: u32 = 0x8001;
    const WM_TAKE_DOWN: u32 = 0x8002;
    const WM_DESTROY: u32 = 0x0002;
    const WM_NULL: u32 = 0x0000;
    /// The number of the icon in the program's own resources (`release/windows/resource.rs`).
    const ICON_NUMBER: usize = 1;
    const NIM_ADD: u32 = 0;
    const NIM_DELETE: u32 = 2;
    const NIM_SETVERSION: u32 = 4;
    const NIF_MESSAGE: u32 = 0x1;
    const NIF_ICON: u32 = 0x2;
    const NIF_TIP: u32 = 0x4;
    const NIF_SHOWTIP: u32 = 0x80;
    const NOTIFYICON_VERSION_4: u32 = 4;
    const IMAGE_ICON: u32 = 1;
    const LR_DEFAULTCOLOR: u32 = 0;
    const SM_CXSMICON: i32 = 49;
    const SM_CYSMICON: i32 = 50;
    /// The icon that Windows has for a program that has none (`IDI_APPLICATION`).
    const IDI_APPLICATION: usize = 32512;
    const WS_POPUP: u32 = 0x8000_0000;
    const WS_EX_TOOLWINDOW: u32 = 0x0000_0080;
    const TPM_RIGHTBUTTON: u32 = 0x0002;
    const TPM_BOTTOMALIGN: u32 = 0x0020;
    const TPM_RETURNCMD: u32 = 0x0100;
    const MF_STRING: u32 = 0;
    const MF_BYCOMMAND: u32 = 0;
    /// How long the program waits for the thread of the icon, at its start and at its end.
    const WAIT: Duration = Duration::from_secs(5);
    const CLASS: &str = "CursioTrayWindow";

    #[repr(C)]
    #[derive(Default)]
    struct Point {
        x: i32,
        y: i32,
    }

    /// `MSG`.
    #[repr(C)]
    #[derive(Default)]
    struct Msg {
        hwnd: isize,
        message: u32,
        wparam: usize,
        lparam: isize,
        time: u32,
        pt: Point,
    }

    /// `WNDCLASSEXW`.
    #[repr(C)]
    struct WndClassEx {
        size: u32,
        style: u32,
        proc: extern "system" fn(isize, u32, usize, isize) -> isize,
        class_extra: i32,
        window_extra: i32,
        instance: isize,
        icon: isize,
        cursor: isize,
        background: isize,
        menu_name: *const u16,
        class_name: *const u16,
        small_icon: isize,
    }

    /// `NOTIFYICONDATAW`, with every member that the version 4 of the icon has.
    #[repr(C)]
    struct NotifyIconData {
        size: u32,
        hwnd: isize,
        id: u32,
        flags: u32,
        callback: u32,
        icon: isize,
        tip: [u16; 128],
        state: u32,
        state_mask: u32,
        info: [u16; 256],
        version: u32,
        info_title: [u16; 64],
        info_flags: u32,
        guid: [u32; 4],
        balloon_icon: isize,
    }

    #[cfg(target_pointer_width = "64")]
    const _: () = assert!(size_of::<NotifyIconData>() == 976, "NOTIFYICONDATAW is 976 bytes on a 64-bit Windows");

    #[link(name = "user32")]
    unsafe extern "system" {
        fn RegisterClassExW(class: *const WndClassEx) -> u16;
        fn CreateWindowExW(ex_style: u32, class: *const u16, name: *const u16, style: u32, x: i32, y: i32, width: i32, height: i32, parent: isize, menu: isize, instance: isize, param: *mut c_void) -> isize;
        fn DefWindowProcW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize;
        fn DestroyWindow(hwnd: isize) -> i32;
        fn GetMessageW(msg: *mut Msg, hwnd: isize, min: u32, max: u32) -> i32;
        fn TranslateMessage(msg: *const Msg) -> i32;
        fn DispatchMessageW(msg: *const Msg) -> isize;
        fn PostMessageW(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> i32;
        fn PostQuitMessage(code: i32);
        fn RegisterWindowMessageW(name: *const u16) -> u32;
        fn CreatePopupMenu() -> isize;
        fn AppendMenuW(menu: isize, flags: u32, id: usize, text: *const u16) -> i32;
        fn SetMenuDefaultItem(menu: isize, item: u32, by_position: u32) -> i32;
        fn TrackPopupMenu(menu: isize, flags: u32, x: i32, y: i32, reserved: i32, hwnd: isize, rect: *const c_void) -> i32;
        fn DestroyMenu(menu: isize) -> i32;
        fn SetForegroundWindow(hwnd: isize) -> i32;
        fn LoadImageW(instance: isize, name: *const u16, kind: u32, width: i32, height: i32, flags: u32) -> isize;
        fn LoadIconW(instance: isize, name: *const u16) -> isize;
        fn GetSystemMetrics(index: i32) -> i32;
        fn DestroyIcon(icon: isize) -> i32;
    }

    #[link(name = "shell32")]
    unsafe extern "system" {
        fn Shell_NotifyIconW(message: u32, data: *const NotifyIconData) -> i32;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        // The same declaration as `backdrop/win32.rs` and `os_conpty/win.rs` make (a different one is a `clashing_extern_declarations` warning).
        fn GetModuleHandleW(name: *const u16) -> *mut std::ffi::c_void;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// The icon of the program: its own, from its resources, at the size that the bar draws; the one that Windows gives a program with none where there is none (a test program has no
    /// resources of the program's). Taken from the system as a handle that this owns.
    fn load_icon(instance: isize) -> isize {
        // SAFETY: the calls take numbers and names that outlive them; a resource that is not there gives a null handle, which is then the stock icon.
        unsafe {
            let (width, height) = (GetSystemMetrics(SM_CXSMICON), GetSystemMetrics(SM_CYSMICON));
            let own = LoadImageW(instance, ICON_NUMBER as *const u16, IMAGE_ICON, width, height, LR_DEFAULTCOLOR);
            if own != 0 { own } else { LoadIconW(0, IDI_APPLICATION as *const u16) }
        }
    }

    /// The data of the icon that every call about it carries.
    fn data(hwnd: isize, icon: isize) -> NotifyIconData {
        let mut tip = [0_u16; 128];
        for (to, from) in tip.iter_mut().zip(wide("Cursio")) {
            *to = from;
        }
        NotifyIconData {
            size: size_of::<NotifyIconData>() as u32,
            hwnd,
            id: 1,
            flags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
            callback: WM_TRAY,
            icon,
            tip,
            state: 0,
            state_mask: 0,
            info: [0; 256],
            version: NOTIFYICON_VERSION_4,
            info_title: [0; 64],
            info_flags: 0,
            guid: [0; 4],
            balloon_icon: 0,
        }
    }

    /// The bar of Windows, as `Icon` asks it.
    struct System {
        hwnd: isize,
        icon: isize,
    }

    impl Shelf for System {
        fn add(&mut self) -> Result<(), String> {
            let data = data(self.hwnd, self.icon);
            // SAFETY: `data` is a `NOTIFYICONDATAW` of the size it says, valid for the call; the window is this thread's.
            let added = unsafe { Shell_NotifyIconW(NIM_ADD, &data) };
            if added == 0 {
                return Err("the taskbar would not take the icon".to_string());
            }
            // The version that says a click on the icon and the key of the menu as events of their own, and the place of the pointer.
            // SAFETY: as above.
            unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) };
            Ok(())
        }

        fn delete(&mut self) {
            let data = data(self.hwnd, self.icon);
            // SAFETY: as in `add`.
            unsafe { Shell_NotifyIconW(NIM_DELETE, &data) };
        }
    }

    /// What the thread of the icon keeps, for the function that the system calls with a message: the icon, what to hand a choice to, and the number of the message that Explorer sends when it
    /// makes the bar anew.
    struct Own {
        icon: Icon<System>,
        deliver: Box<dyn Fn(Command) + Send>,
        taskbar_created: u32,
    }

    thread_local! {
        static OWN: RefCell<Option<Own>> = const { RefCell::new(None) };
    }

    /// The function the system calls with every message of the icon's window.
    extern "system" fn window_proc(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize {
        let again = OWN.with(|own| own.borrow().as_ref().map(|own| own.taskbar_created));
        match message {
            WM_TRAY => match event_of(wparam, lparam) {
                Some(Event::Select) => deliver(Command::Show),
                Some(Event::Menu { x, y }) => {
                    if let Some(command) = choose(hwnd, x, y) {
                        deliver(command);
                    }
                }
                None => {}
            },
            WM_TAKE_DOWN => {
                OWN.with(|own| {
                    if let Some(own) = own.borrow_mut().as_mut() {
                        own.icon.take_down();
                    }
                });
                // SAFETY: the window is this thread's.
                unsafe { DestroyWindow(hwnd) };
            }
            WM_DESTROY => {
                // SAFETY: ends the loop of this thread.
                unsafe { PostQuitMessage(0) };
            }
            other if Some(other) == again => OWN.with(|own| {
                if let Some(own) = own.borrow_mut().as_mut() {
                    own.icon.taskbar_made_again();
                }
            }),
            _ => {
                // SAFETY: a message that this window does not take is the system's to answer.
                return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
            }
        }
        0
    }

    fn deliver(command: Command) {
        OWN.with(|own| {
            if let Some(own) = own.borrow().as_ref() {
                (own.deliver)(command);
            }
        });
    }

    /// The menu, at `x`, `y` of the screen: what is chosen in it, or nothing where it is put away.
    fn choose(hwnd: isize, x: i32, y: i32) -> Option<Command> {
        // SAFETY: the menu is made, shown and destroyed here; its texts live through the calls.
        unsafe {
            let menu = CreatePopupMenu();
            if menu == 0 {
                return None;
            }
            for (id, command) in ROWS {
                AppendMenuW(menu, MF_STRING, id as usize, wide(row_words(command)).as_ptr());
            }
            SetMenuDefaultItem(menu, ROWS[0].0, MF_BYCOMMAND);
            // A menu of a program that is not in front stays on the screen after a click elsewhere unless the program is made the one in front first, and is given a message after (the system's own
            // advice for the menu of an icon).
            SetForegroundWindow(hwnd);
            let chosen = TrackPopupMenu(menu, TPM_RIGHTBUTTON | TPM_BOTTOMALIGN | TPM_RETURNCMD, x, y, 0, hwnd, std::ptr::null());
            PostMessageW(hwnd, WM_NULL, 0, 0);
            DestroyMenu(menu);
            let chosen = u32::try_from(chosen).ok()?;
            ROWS.iter().find(|(id, _)| *id == chosen).map(|(_, command)| *command)
        }
    }

    /// The thread of the icon, until the window is told to take it down: makes the window, puts the icon on the bar, says how that went, and carries the messages.
    fn run(deliver: Box<dyn Fn(Command) + Send>, started: mpsc::Sender<Result<isize, String>>) {
        // SAFETY: every call takes handles that this thread made or numbers, and names that live through the call.
        unsafe {
            let instance = GetModuleHandleW(std::ptr::null()) as isize;
            let class = wide(CLASS);
            let description = WndClassEx {
                size: size_of::<WndClassEx>() as u32,
                style: 0,
                proc: window_proc,
                class_extra: 0,
                window_extra: 0,
                instance,
                icon: 0,
                cursor: 0,
                background: 0,
                menu_name: std::ptr::null(),
                class_name: class.as_ptr(),
                small_icon: 0,
            };
            // A class that is there already (the thread is started again in the same program, as a test does) is the same class.
            RegisterClassExW(&description);
            let hwnd = CreateWindowExW(WS_EX_TOOLWINDOW, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, 0, 0, 0, 0, instance, std::ptr::null_mut());
            if hwnd == 0 {
                let _ = started.send(Err("the taskbar would not take the icon".to_string()));
                return;
            }
            let taskbar_created = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
            let icon = load_icon(instance);
            let mut own = Own { icon: Icon::new(System { hwnd, icon }), deliver, taskbar_created };
            if let Err(why) = own.icon.put() {
                let _ = started.send(Err(why));
                DestroyWindow(hwnd);
                if icon != 0 {
                    DestroyIcon(icon);
                }
                return;
            }
            OWN.with(|slot| *slot.borrow_mut() = Some(own));
            let _ = started.send(Ok(hwnd));
            let mut msg = Msg::default();
            while GetMessageW(&mut msg, 0, 0, 0) > 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            // The icon is off the bar (`WM_TAKE_DOWN`), and the picture that was loaded for it is let go of.
            OWN.with(|slot| drop(slot.borrow_mut().take()));
            if icon != 0 {
                DestroyIcon(icon);
            }
        }
    }

    /// The icon on the bar, for as long as this is kept: dropped, it is taken off. What a person asks of it (a click, a row of its menu) is handed to the function it was started with, from
    /// the thread of the icon.
    pub(crate) struct Tray {
        hwnd: isize,
        ended: mpsc::Receiver<()>,
    }

    impl Tray {
        /// Puts the icon on the bar. Why it could not be, in words, where it could not.
        pub(crate) fn start(deliver: impl Fn(Command) + Send + 'static) -> Result<Tray, String> {
            let (started, hears) = mpsc::channel();
            let (ends, ended) = mpsc::channel();
            std::thread::Builder::new()
                .name("cursio-tray".to_string())
                .spawn(move || {
                    run(Box::new(deliver), started);
                    let _ = ends.send(());
                })
                .map_err(|error| format!("the taskbar would not take the icon ({})", crate::io_words::why(&error)))?;
            let hwnd = hears.recv_timeout(WAIT).map_err(|_| "the taskbar would not take the icon".to_string())??;
            Ok(Tray { hwnd, ended })
        }

        /// The window that the icon's messages go to, for a test to send them to.
        #[cfg(test)]
        pub(crate) fn window(&self) -> isize {
            self.hwnd
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            // SAFETY: the window is the thread's own and may be gone: a message to a window that is gone is refused, and that is all.
            unsafe { PostMessageW(self.hwnd, WM_TAKE_DOWN, 0, 0) };
            // The thread takes the icon off and ends; a menu that is open when the program ends would hold it, and the program does not wait for that.
            let _ = self.ended.recv_timeout(WAIT);
        }
    }

    /// The icon on the real bar, tried for a moment (it needs no window of the program and no permission, and what it puts on the bar ends with the test program).
    #[cfg(test)]
    mod system {
        use super::super::NIN_SELECT;
        use super::*;
        use std::sync::{Arc, Mutex};
        use std::time::Instant;

        /// `NIM_MODIFY`.
        const NIM_MODIFY: u32 = 1;

        /// Whether the system still knows the icon: a change of it is taken only while it is on the bar.
        fn on_the_bar(hwnd: isize) -> bool {
            let data = data(hwnd, 0);
            let data = NotifyIconData { flags: NIF_MESSAGE, ..data };
            // SAFETY: `data` is a `NOTIFYICONDATAW` of the size it says, valid for the call.
            unsafe { Shell_NotifyIconW(NIM_MODIFY, &data) != 0 }
        }

        #[test]
        fn the_icon_is_on_the_bar_while_it_is_kept_a_click_on_it_asks_for_the_window_and_it_is_gone_when_dropped() {
            let asked = Arc::new(Mutex::new(Vec::new()));
            let tray = match Tray::start({
                let asked = Arc::clone(&asked);
                move |command| asked.lock().unwrap().push(command)
            }) {
                Ok(tray) => tray,
                Err(why) if why.starts_with("the taskbar would not take") => {
                    // A session with no taskbar (a service, a build machine's session of no user) has none to put an icon on.
                    println!("SKIPPED: {}: there is no taskbar to put an icon on here ({why})", std::thread::current().name().unwrap_or("a test"));
                    return;
                }
                Err(other) => panic!("{other}"),
            };
            let hwnd = tray.window();
            assert!(on_the_bar(hwnd), "the system knows the icon while it is kept");
            // The system's own message for a click on the icon: the low word of `lparam` is `NIN_SELECT`.
            // SAFETY: the window is the thread's own, and the message is a number.
            assert_ne!(unsafe { PostMessageW(hwnd, WM_TRAY, 0, NIN_SELECT as isize) }, 0);
            let until = Instant::now() + crate::testkit::slack_for(Duration::from_secs(3));
            while asked.lock().unwrap().is_empty() && Instant::now() < until {
                std::thread::sleep(Duration::from_millis(10));
            }
            assert_eq!(*asked.lock().unwrap(), [Command::Show], "a click on the icon asks for the window");
            drop(tray);
            assert!(!on_the_bar(hwnd), "the icon of a program that is let go of is not left on the bar");
        }
    }
}

#[cfg(test)]
mod rebuild_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// The bar as a recorder: what it was asked, and whether it refuses to take the icon.
    #[derive(Default)]
    struct Recorder {
        calls: Vec<&'static str>,
        refuse: bool,
    }

    impl Shelf for Recorder {
        fn add(&mut self) -> Result<(), String> {
            self.calls.push("add");
            if self.refuse { Err("the taskbar would not take the icon".to_string()) } else { Ok(()) }
        }
        fn delete(&mut self) {
            self.calls.push("delete");
        }
    }

    #[test]
    fn a_click_on_the_icon_asks_for_the_window_and_the_right_click_for_the_menu_where_the_pointer_is() {
        assert_eq!(event_of(0, NIN_SELECT as isize), Some(Event::Select));
        assert_eq!(event_of(0, NIN_KEYSELECT as isize), Some(Event::Select), "Enter or Space on the icon is a click");
        // The place is two signed words: a screen to the left of the main one is below zero.
        let place = |x: i16, y: i16| usize::from(x as u16) | (usize::from(y as u16) << 16);
        assert_eq!(event_of(place(1800, 1040), WM_CONTEXTMENU as isize), Some(Event::Menu { x: 1800, y: 1040 }));
        assert_eq!(event_of(place(-1900, 20), WM_CONTEXTMENU as isize), Some(Event::Menu { x: -1900, y: 20 }));
        // The id of the icon is in the high word of `lparam` and says nothing of the event.
        assert_eq!(event_of(0, (7 << 16) | NIN_SELECT as isize), Some(Event::Select));
        // The pointer going over the icon, and a button going down, ask nothing.
        for message in [0x0200_u32, 0x0201, 0x0202, 0x0204] {
            assert_eq!(event_of(0, message as isize), None, "{message:#x}");
        }
    }

    #[test]
    fn the_menu_of_the_icon_has_the_row_that_shows_the_window_and_the_row_that_ends_the_program_in_the_words_of_the_system() {
        assert_eq!(ROWS.map(|(_, command)| command), [Command::Show, Command::Quit]);
        let numbers = ROWS.map(|(id, _)| id);
        assert!(numbers[0] != numbers[1] && !numbers.contains(&0), "a row of a menu has a number of its own, and 0 is no row: it is what the menu gives back when nothing is chosen");
        assert_eq!(ROWS.map(|(_, command)| row_words_as(false, command)), ["Show Cursio", "Quit Cursio"]);
        assert_eq!(ROWS.map(|(_, command)| row_words_as(true, command)), ["Show Cursio", "Exit Cursio"], "a Windows program says Exit");
        assert_eq!(row_words_as(true, Command::Toggle), "", "a command that is no row has no words");
    }

    #[test]
    fn the_icon_is_put_on_the_bar_once_put_back_when_the_bar_is_made_anew_and_taken_off_once() {
        let mut icon = Icon::new(Recorder::default());
        icon.put().unwrap();
        icon.put().unwrap();
        assert_eq!(icon.shelf.calls, ["add"], "an icon that is on the bar is not put there again");
        icon.taskbar_made_again();
        assert_eq!(icon.shelf.calls, ["add", "add"], "the bar that Explorer made anew has none, so it is put back");
        icon.take_down();
        icon.take_down();
        assert_eq!(icon.shelf.calls, ["add", "add", "delete"], "it is taken off once, however often it is asked");
        icon.taskbar_made_again();
        assert_eq!(icon.shelf.calls.len(), 3, "an icon that was taken off is not put back by the bar being made anew");
    }

    #[test]
    fn an_icon_that_the_bar_refused_says_why_and_leaves_nothing_to_take_off() {
        let mut icon = Icon::new(Recorder { refuse: true, ..Recorder::default() });
        assert_eq!(icon.put(), Err("the taskbar would not take the icon".to_string()));
        icon.take_down();
        assert_eq!(icon.shelf.calls, ["add"], "an icon that is not on the bar is not taken off it");
        // An icon that was never put anywhere is left alone when it is dropped.
        let log = {
            let never = Icon::new(Recorder::default());
            never.shelf.calls.len()
        };
        assert_eq!(log, 0);
    }

    #[test]
    fn dropping_the_icon_takes_it_off_the_bar_which_is_how_it_lives_only_as_long_as_the_program() {
        use std::cell::RefCell;
        use std::rc::Rc;
        struct Logged(Rc<RefCell<Vec<&'static str>>>);
        impl Shelf for Logged {
            fn add(&mut self) -> Result<(), String> {
                self.0.borrow_mut().push("add");
                Ok(())
            }
            fn delete(&mut self) {
                self.0.borrow_mut().push("delete");
            }
        }
        let calls = Rc::new(RefCell::new(Vec::new()));
        {
            let mut icon = Icon::new(Logged(Rc::clone(&calls)));
            icon.put().unwrap();
        }
        assert_eq!(*calls.borrow(), ["add", "delete"]);
    }
}
