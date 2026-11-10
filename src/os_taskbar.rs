//! The number on the taskbar button of the window: what Windows has where a Mac has the badge on the Dock icon. The system lays a small picture over
//! the corner of the button's icon (`ITaskbarList3::SetOverlayIcon`); this file draws the picture and hands it over.
//!
//! The number is not decided here. It is `notify::dock_label`'s: none while the window is in front, none with the setting off, `99+` past 99, from
//! the same count that the Mac shows. This file takes that text. The picture is drawn by code from the text (a disc, a rim, and a font of three
//! cells by five), so that no image file goes with the program and a test reads the pixels back. Where the picture goes is behind [`Overlay`], so
//! the rule of when the button is touched is tested with a recorder, and Windows is only the last step.
//!
//! The calls are declared here, as `os_identity` declares its own. Nothing is registered or written anywhere: the taskbar holds the picture for the
//! life of the window, and the window's end takes it away.

/// How many pixels a side the picture is. The taskbar lays an overlay at the size of a small icon (16 at the usual scale) and shrinks ours to it:
/// twice that keeps the digits clear on a screen that is scaled up.
pub const SIDE: usize = 32;

/// The red of the disc, and the white of its rim and of the digits.
const RED: [u8; 3] = [196, 43, 28];
const WHITE: [u8; 3] = [255, 255, 255];

/// How wide the white rim is, in pixels of the picture.
const RIM: f32 = 2.0;

/// The most characters that the picture holds, which is `99+`.
const MOST_GLYPHS: usize = 3;

/// The picture of a number: `SIDE` rows of `SIDE` pixels of four bytes each (red, green, blue, alpha; the colour is not yet multiplied by the
/// alpha), the top row first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Badge {
    pub rgba: Vec<u8>,
}

/// A digit, or the plus, as five rows of three cells, the top row first and the left cell the highest bit of a row.
fn glyph(c: char) -> Option<[u8; 5]> {
    Some(match c {
        '0' => [0b111, 0b101, 0b101, 0b101, 0b111],
        '1' => [0b010, 0b110, 0b010, 0b010, 0b111],
        '2' => [0b111, 0b001, 0b111, 0b100, 0b111],
        '3' => [0b111, 0b001, 0b111, 0b001, 0b111],
        '4' => [0b101, 0b101, 0b111, 0b001, 0b001],
        '5' => [0b111, 0b100, 0b111, 0b001, 0b111],
        '6' => [0b111, 0b100, 0b111, 0b101, 0b111],
        '7' => [0b111, 0b001, 0b001, 0b001, 0b001],
        '8' => [0b111, 0b101, 0b111, 0b101, 0b111],
        '9' => [0b111, 0b101, 0b111, 0b001, 0b111],
        '+' => [0b000, 0b010, 0b111, 0b010, 0b000],
        _ => return None,
    })
}

/// One pixel of the disc and its rim, from how much of the pixel each of them covers (sixteen points are looked at in it, so the edge is soft).
/// A pixel the disc does not touch is clear.
fn disc_pixel(x: usize, y: usize) -> [u8; 4] {
    const POINTS: usize = 4;
    let centre = SIDE as f32 / 2.0;
    let (mut rim, mut field) = (0_u32, 0_u32);
    for row in 0..POINTS {
        for column in 0..POINTS {
            let dx = x as f32 + (column as f32 + 0.5) / POINTS as f32 - centre;
            let dy = y as f32 + (row as f32 + 0.5) / POINTS as f32 - centre;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= centre - RIM {
                field += 1;
            } else if distance <= centre {
                rim += 1;
            }
        }
    }
    let covered = rim + field;
    if covered == 0 {
        return [0, 0, 0, 0];
    }
    let mix = |channel: usize| ((u32::from(WHITE[channel]) * rim + u32::from(RED[channel]) * field + covered / 2) / covered) as u8;
    [mix(0), mix(1), mix(2), ((255 * covered + 8) / 16) as u8]
}

/// The picture of `label`, the text of the number (`notify::dock_label`: `1` to `99`, or `99+`): white digits in the middle of a red disc with a
/// white rim. The fewer the characters the larger each is drawn, in whole pixels, so that the digits are never soft.
pub fn badge(label: &str) -> Badge {
    let glyphs: Vec<[u8; 5]> = label.chars().filter_map(glyph).take(MOST_GLYPHS).collect();
    let scale = match glyphs.len() {
        0 | 1 => 4,
        2 => 3,
        _ => 2,
    };
    // Each character is three cells and a blank one after it, the last without the blank.
    let cells_wide = (glyphs.len() * 4).saturating_sub(1);
    let (left, top) = ((SIDE - cells_wide * scale) / 2, (SIDE - 5 * scale) / 2);
    let lit = |x: usize, y: usize| {
        if x < left || y < top {
            return false;
        }
        let (cell_x, cell_y) = ((x - left) / scale, (y - top) / scale);
        let (which, within) = (cell_x / 4, cell_x % 4);
        cell_y < 5 && within < 3 && glyphs.get(which).is_some_and(|rows| (rows[cell_y] >> (2 - within)) & 1 == 1)
    };
    let mut rgba = Vec::with_capacity(SIDE * SIDE * 4);
    for y in 0..SIDE {
        for x in 0..SIDE {
            rgba.extend_from_slice(&if lit(x, y) { [255, 255, 255, 255] } else { disc_pixel(x, y) });
        }
    }
    Badge { rgba }
}

/// The pixels as a Windows icon wants them: blue, green, red and alpha of each pixel, the colour already multiplied by the alpha.
pub fn premultiplied_bgra(badge: &Badge) -> Vec<u8> {
    badge
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|pixel| {
            let alpha = u32::from(pixel[3]);
            let multiplied = |channel: u8| ((u32::from(channel) * alpha + 127) / 255) as u8;
            [multiplied(pixel[2]), multiplied(pixel[1]), multiplied(pixel[0]), pixel[3]]
        })
        .collect()
}

/// What a screen reader says of the picture: the number, and that it counts what needs the person (the words of the rest of the program).
pub fn read_out(label: &str) -> String {
    format!("{label} {}", if label == "1" { "needs you" } else { "need you" })
}

/// What the taskbar button of a window shows of the number: a picture laid over its icon, or nothing.
pub trait Overlay {
    /// Puts `badge` over the icon, with `words` for a person who cannot see it, or takes the picture away (`None`). An error is the system's
    /// word for why it did not.
    fn put(&mut self, badge: Option<(&Badge, &str)>) -> Result<(), String>;
}

/// An overlay that is kept as a boxed one is the one it holds: the shell keeps one that a test can replace.
impl<T: Overlay + ?Sized> Overlay for Box<T> {
    fn put(&mut self, badge: Option<(&Badge, &str)>) -> Result<(), String> {
        (**self).put(badge)
    }
}

/// The number on one button, kept in step with the number that is asked for: the overlay is touched only when the text changes, and a try that
/// failed is made again with the next ask.
pub struct Button<O: Overlay> {
    overlay: O,
    /// What the button is known to show: nothing, as a button starts, or a number. `None` after a try that failed.
    shown: Option<Option<String>>,
}

impl<O: Overlay> Button<O> {
    pub fn new(overlay: O) -> Self {
        Button { overlay, shown: Some(None) }
    }

    /// Shows `label`, the text that `notify::dock_label` gives, or no number for `None`. Whether the overlay was touched.
    pub fn show(&mut self, label: Option<&str>) -> bool {
        let wanted = label.map(str::to_string);
        if self.shown.as_ref() == Some(&wanted) {
            return false;
        }
        let done = match label {
            Some(label) => self.overlay.put(Some((&badge(label), read_out(label).as_str()))),
            None => self.overlay.put(None),
        };
        self.shown = done.is_ok().then_some(wanted);
        true
    }
}

#[cfg(all(windows, feature = "gui"))]
pub use native::Taskbar;

/// The taskbar's own object for a button, asked through COM.
#[cfg(all(windows, feature = "gui"))]
mod native {
    use super::{Badge, Overlay, SIDE, premultiplied_bgra};
    use std::ffi::c_void;
    use std::ptr;

    type HResult = i32;

    #[repr(C)]
    struct Guid {
        data1: u32,
        data2: u16,
        data3: u16,
        data4: [u8; 8],
    }

    /// `CLSID_TaskbarList`: the object that the taskbar's buttons are asked of.
    static CLSID_TASKBAR_LIST: Guid = Guid { data1: 0x56fd_f344, data2: 0xfd6d, data3: 0x11d0, data4: [0x95, 0x8a, 0x00, 0x60, 0x97, 0xc9, 0xa0, 0x90] };
    /// `IID_ITaskbarList3`: the form of it that has the overlay.
    static IID_ITASKBAR_LIST3: Guid = Guid { data1: 0xea1a_fb91, data2: 0x9e28, data3: 0x4b86, data4: [0x90, 0xe9, 0x9e, 0x9f, 0x8a, 0x5e, 0xef, 0xaf] };

    const COINIT_APARTMENTTHREADED: u32 = 0x2;
    const CLSCTX_INPROC_SERVER: u32 = 0x1;
    const RPC_E_CHANGED_MODE: HResult = 0x8001_0106_u32 as HResult;
    const BI_RGB: u32 = 0;
    const DIB_RGB_COLORS: u32 = 0;

    /// The methods of `ITaskbarList3` in their order (`IUnknown`, then `ITaskbarList`, `ITaskbarList2` and `ITaskbarList3`). Only the ones that are
    /// called have a type; the others only keep the place.
    #[repr(C)]
    struct TaskbarList3Vtable {
        query_interface: *const c_void,
        add_ref: *const c_void,
        release: unsafe extern "system" fn(this: *mut c_void) -> u32,
        hr_init: unsafe extern "system" fn(this: *mut c_void) -> HResult,
        // AddTab, DeleteTab, ActivateTab, SetActiveAlt, MarkFullscreenWindow, SetProgressValue, SetProgressState, RegisterTab, UnregisterTab,
        // SetTabOrder, SetTabActive, ThumbBarAddButtons, ThumbBarUpdateButtons, ThumbBarSetImageList.
        not_called: [*const c_void; 14],
        set_overlay_icon: unsafe extern "system" fn(this: *mut c_void, window: isize, icon: isize, description: *const u16) -> HResult,
    }

    #[repr(C)]
    struct BitmapInfoHeader {
        size: u32,
        width: i32,
        height: i32,
        planes: u16,
        bit_count: u16,
        compression: u32,
        size_image: u32,
        x_pixels_per_metre: i32,
        y_pixels_per_metre: i32,
        colours_used: u32,
        colours_important: u32,
    }

    #[repr(C)]
    struct BitmapInfo {
        header: BitmapInfoHeader,
        colours: [u32; 1],
    }

    #[repr(C)]
    struct IconInfo {
        is_icon: i32,
        x_hotspot: u32,
        y_hotspot: u32,
        mask: isize,
        colour: isize,
    }

    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CoInitializeEx(reserved: *const c_void, flags: u32) -> HResult;
        fn CoCreateInstance(class: *const Guid, outer: *mut c_void, context: u32, interface: *const Guid, object: *mut *mut c_void) -> HResult;
    }

    #[link(name = "user32")]
    unsafe extern "system" {
        fn CreateIconIndirect(info: *const IconInfo) -> isize;
        fn DestroyIcon(icon: isize) -> i32;
    }

    #[link(name = "gdi32")]
    unsafe extern "system" {
        fn CreateDIBSection(dc: isize, info: *const BitmapInfo, usage: u32, bits: *mut *mut c_void, section: isize, offset: u32) -> isize;
        fn CreateBitmap(width: i32, height: i32, planes: u32, bits_per_pixel: u32, bits: *const c_void) -> isize;
        fn DeleteObject(object: isize) -> i32;
    }

    /// The text as the calls take it: UTF-16, ended by a zero.
    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// An icon of the system made from a picture, let go when it is dropped (the taskbar keeps a copy of its own).
    struct Icon(isize);

    impl Icon {
        fn of(badge: &Badge) -> Result<Icon, String> {
            let pixels = premultiplied_bgra(badge);
            if pixels.len() != SIDE * SIDE * 4 {
                return Err(format!("the picture is {} bytes, not {}", pixels.len(), SIDE * SIDE * 4));
            }
            let side = SIDE as i32;
            let info = BitmapInfo {
                header: BitmapInfoHeader {
                    size: size_of::<BitmapInfoHeader>() as u32,
                    width: side,
                    // A negative height is a picture whose top row comes first, as ours does.
                    height: -side,
                    planes: 1,
                    bit_count: 32,
                    compression: BI_RGB,
                    size_image: 0,
                    x_pixels_per_metre: 0,
                    y_pixels_per_metre: 0,
                    colours_used: 0,
                    colours_important: 0,
                },
                colours: [0],
            };
            let mut bits: *mut c_void = ptr::null_mut();
            // SAFETY: `info` describes a 32-bit picture of the side that we have, with its top row first; `bits` is where the call puts the address
            // of the memory that the picture it makes owns.
            let colour = unsafe { CreateDIBSection(0, &info, DIB_RGB_COLORS, &mut bits, 0, 0) };
            if colour == 0 || bits.is_null() {
                return Err(format!("CreateDIBSection: {}", std::io::Error::last_os_error()));
            }
            // SAFETY: `bits` is the memory of a picture of the side by the side with four bytes to a pixel, and `pixels` was checked to be as long.
            unsafe { ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len()) };
            // The mask has a bit for each pixel, none of them set: the picture has its own alpha, and a row of the mask is a whole number of 16 bits.
            let mask_bits = [0_u8; SIDE / 8 * SIDE];
            // SAFETY: `mask_bits` is `side` rows of `side` bits, which is what is asked for.
            let mask = unsafe { CreateBitmap(side, side, 1, 1, mask_bits.as_ptr().cast()) };
            if mask == 0 {
                let error = std::io::Error::last_os_error();
                // SAFETY: `colour` is ours, made above, and nothing else holds it.
                unsafe { DeleteObject(colour) };
                return Err(format!("CreateBitmap: {error}"));
            }
            let icon_info = IconInfo { is_icon: 1, x_hotspot: 0, y_hotspot: 0, mask, colour };
            // SAFETY: both pictures are live; the call makes an icon with a copy of them.
            let icon = unsafe { CreateIconIndirect(&icon_info) };
            let error = (icon == 0).then(std::io::Error::last_os_error);
            // SAFETY: both pictures are ours, made above, and the icon has its own copy.
            unsafe {
                DeleteObject(mask);
                DeleteObject(colour);
            }
            match error {
                Some(error) => Err(format!("CreateIconIndirect: {error}")),
                None => Ok(Icon(icon)),
            }
        }
    }

    impl Drop for Icon {
        fn drop(&mut self) {
            if self.0 != 0 {
                // SAFETY: the icon is ours, made by `Icon::of`, and nothing is using it once the taskbar has been given it.
                unsafe { DestroyIcon(self.0) };
            }
        }
    }

    /// The taskbar's object for buttons, held while the program runs. It belongs to the thread that made it: the window's.
    struct List(*mut c_void);

    impl List {
        fn make() -> Result<List, String> {
            // SAFETY: the call takes no pointer but a null one that is reserved; the answer is read before the thread is used with COM.
            let begun = unsafe { CoInitializeEx(ptr::null(), COINIT_APARTMENTTHREADED) };
            // A thread that has COM already (the window's has, from GPUI) answers that it has, or that it has it another way: both do for this.
            if begun < 0 && begun != RPC_E_CHANGED_MODE {
                return Err(format!("CoInitializeEx: {begun:#010x}"));
            }
            let mut object: *mut c_void = ptr::null_mut();
            // SAFETY: the two ids are statics of this file, and `object` is where the call puts the pointer to what it makes.
            let made = unsafe { CoCreateInstance(&CLSID_TASKBAR_LIST, ptr::null_mut(), CLSCTX_INPROC_SERVER, &IID_ITASKBAR_LIST3, &mut object) };
            if made < 0 || object.is_null() {
                return Err(format!("CoCreateInstance(TaskbarList): {made:#010x}"));
            }
            let list = List(object);
            // SAFETY: `object` is a live `ITaskbarList3`, which was asked for by that id, and `HrInit` is the first of its methods after `IUnknown`'s.
            let started = unsafe { (list.methods().hr_init)(list.0) };
            if started < 0 {
                return Err(format!("ITaskbarList::HrInit: {started:#010x}"));
            }
            Ok(list)
        }

        fn methods(&self) -> &TaskbarList3Vtable {
            // SAFETY: the first word of a COM object is the pointer to the table of its methods, which lives as long as the object does.
            unsafe { &**self.0.cast::<*const TaskbarList3Vtable>() }
        }
    }

    impl Drop for List {
        fn drop(&mut self) {
            // SAFETY: the object is ours, with the one reference that the call that made it gave.
            unsafe { (self.methods().release)(self.0) };
        }
    }

    /// The taskbar button of a window, as the place for the overlay.
    pub struct Taskbar {
        window: isize,
        list: Option<List>,
    }

    impl Taskbar {
        /// The button of the window that has this handle (`HWND`). A handle that is none gives an overlay that says so each time it is asked.
        pub fn new(window: isize) -> Taskbar {
            Taskbar { window, list: None }
        }
    }

    impl Overlay for Taskbar {
        fn put(&mut self, badge: Option<(&Badge, &str)>) -> Result<(), String> {
            if self.window == 0 {
                return Err("the window has no handle".to_string());
            }
            if self.list.is_none() {
                self.list = Some(List::make()?);
            }
            let list = self.list.as_ref().expect("the list was made above");
            let (icon, words) = match badge {
                Some((badge, words)) => (Icon::of(badge)?, Some(wide(words))),
                None => (Icon(0), None),
            };
            let words_at = words.as_ref().map_or(ptr::null(), |words| words.as_ptr());
            // SAFETY: `list` is a live `ITaskbarList3` of this thread; `icon` is an icon of ours or none, and `words_at` is null or the text of UTF-16 ended
            // by a zero that stays where it is through the call, which keeps copies of both.
            let done = unsafe { (list.methods().set_overlay_icon)(list.0, self.window, icon.0, words_at) };
            if done < 0 {
                return Err(format!("ITaskbarList3::SetOverlayIcon: {done:#010x}"));
            }
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pixel of a picture.
    fn pixel(badge: &Badge, x: usize, y: usize) -> [u8; 4] {
        let at = (y * SIDE + x) * 4;
        badge.rgba[at..at + 4].try_into().unwrap()
    }

    /// How many pixels of the picture are plain white, well inside the rim: what the digits are made of.
    fn digit_pixels(badge: &Badge) -> usize {
        let middle = SIDE as f32 / 2.0;
        (0..SIDE)
            .flat_map(|y| (0..SIDE).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let (dx, dy) = (x as f32 + 0.5 - middle, y as f32 + 0.5 - middle);
                (dx * dx + dy * dy).sqrt() < 13.5 && pixel(badge, x, y) == [255, 255, 255, 255]
            })
            .count()
    }

    #[test]
    fn a_number_is_white_digits_on_a_red_disc_with_a_white_rim_and_clear_corners() {
        for label in ["1", "9", "10", "99", "99+"] {
            let picture = badge(label);
            assert_eq!(picture.rgba.len(), SIDE * SIDE * 4, "{label}");
            for (x, y) in [(0, 0), (SIDE - 1, 0), (0, SIDE - 1), (SIDE - 1, SIDE - 1)] {
                assert_eq!(pixel(&picture, x, y)[3], 0, "{label}: the corner ({x}, {y}) is clear");
            }
            assert_eq!(pixel(&picture, SIDE / 2, 0), [255, 255, 255, 255], "{label}: the rim is white, at the top of the disc");
            assert_eq!(pixel(&picture, SIDE / 2, 3), [RED[0], RED[1], RED[2], 255], "{label}: the disc is red, above the digits");
            assert_eq!(pixel(&picture, 3, SIDE / 2), [RED[0], RED[1], RED[2], 255], "{label}: and beside them");
        }
    }

    #[test]
    fn the_digits_are_the_font_at_the_largest_size_that_fits() {
        // Cells that a character lights, and the size of a cell in pixels: four for one character, three for two, two for three.
        for (label, cells, scale) in [("1", 8, 4), ("9", 12, 4), ("10", 8 + 12, 3), ("99", 12 + 12, 3), ("99+", 12 + 12 + 5, 2)] {
            assert_eq!(digit_pixels(&badge(label)), cells * scale * scale, "{label}");
        }
    }

    #[test]
    fn each_text_has_its_own_picture_and_the_same_text_the_same_one() {
        let labels = ["1", "2", "9", "10", "11", "99", "99+"];
        for (first, one) in labels.iter().enumerate() {
            assert_eq!(badge(one), badge(one), "{one}");
            for other in &labels[first + 1..] {
                assert_ne!(badge(one), badge(other), "{one} and {other} look the same");
            }
        }
    }

    #[test]
    fn a_text_with_nothing_to_draw_is_the_disc_alone() {
        for label in ["", "x"] {
            assert_eq!(digit_pixels(&badge(label)), 0, "{label:?}");
        }
        assert_eq!(badge("x"), badge(""));
    }

    #[test]
    fn the_system_is_given_blue_green_red_and_the_colour_multiplied_by_the_alpha() {
        let two = Badge { rgba: vec![200, 100, 50, 128, 0, 0, 0, 0, 196, 43, 28, 255] };
        assert_eq!(premultiplied_bgra(&two), vec![25, 50, 100, 128, 0, 0, 0, 0, 28, 43, 196, 255]);
        let whole = premultiplied_bgra(&badge("7"));
        assert_eq!(whole.len(), SIDE * SIDE * 4);
        assert_eq!(&whole[(SIDE / 2) * 4..(SIDE / 2) * 4 + 4], [255, 255, 255, 255], "the rim, opaque, is as it was");
        assert_eq!(&whole[..4], [0, 0, 0, 0], "a clear corner is clear");
    }

    #[test]
    fn what_a_screen_reader_says_of_the_number_is_the_number_and_what_it_counts() {
        assert_eq!(read_out("1"), "1 needs you");
        assert_eq!(read_out("3"), "3 need you");
        assert_eq!(read_out("99+"), "99+ need you");
    }

    /// A button that remembers what it was asked, and can be made to refuse.
    #[derive(Default)]
    struct Recorder {
        asked: Vec<Option<(Badge, String)>>,
        refuse: bool,
    }

    impl Overlay for &mut Recorder {
        fn put(&mut self, badge: Option<(&Badge, &str)>) -> Result<(), String> {
            self.asked.push(badge.map(|(badge, words)| (badge.clone(), words.to_string())));
            if self.refuse { Err("refused".to_string()) } else { Ok(()) }
        }
    }

    #[test]
    fn the_button_is_touched_only_when_the_number_changes() {
        let mut recorder = Recorder::default();
        let mut button = Button::new(&mut recorder);
        let steps = [(None, false), (Some("1"), true), (Some("1"), false), (Some("2"), true), (Some("2"), false), (None, true), (None, false)];
        let touched: Vec<bool> = steps.iter().map(|(label, _)| button.show(*label)).collect();
        assert_eq!(touched, steps.iter().map(|(_, touch)| *touch).collect::<Vec<_>>(), "a button starts with no number: nothing to take away");
        drop(button);
        assert_eq!(recorder.asked.len(), 3);
        assert_eq!(recorder.asked[0], Some((badge("1"), "1 needs you".to_string())));
        assert_eq!(recorder.asked[1], Some((badge("2"), "2 need you".to_string())));
        assert_eq!(recorder.asked[2], None, "the number goes with a None");
    }

    #[test]
    fn a_try_the_system_refused_is_made_again_with_the_next_ask() {
        let mut recorder = Recorder { refuse: true, ..Recorder::default() };
        let mut button = Button::new(&mut recorder);
        assert!(button.show(Some("4")));
        assert!(button.show(Some("4")), "it did not take: the same number is put again");
        drop(button);
        recorder.refuse = false;
        let mut button = Button::new(&mut recorder);
        assert!(button.show(Some("4")));
        assert!(!button.show(Some("4")), "it took, and the same number is left alone");
        drop(button);
        assert_eq!(recorder.asked.len(), 3);
    }

    #[cfg(feature = "gui")]
    #[test]
    fn the_button_carries_the_number_that_the_dock_would_and_none_when_it_would_carry_none() {
        use crate::notify::dock_label;
        let mut recorder = Recorder::default();
        let mut button = Button::new(&mut recorder);
        // The count, and the text that the one function for the number makes of it: what the Dock shows is what the button shows.
        for (asks, text) in [(1, "1"), (9, "9"), (10, "10"), (99, "99"), (100, "99+"), (250, "99+")] {
            let label = dock_label(true, asks, false);
            assert_eq!(label.as_deref(), Some(text), "{asks} asks");
            button.show(label.as_deref());
        }
        // The window in front, the setting off, and nothing that asks: no number.
        for label in [dock_label(true, 3, true), dock_label(false, 3, false), dock_label(true, 0, false)] {
            assert_eq!(label, None);
            button.show(label.as_deref());
        }
        drop(button);
        let drawn: Vec<Badge> = recorder.asked.iter().flatten().map(|(badge, _)| badge.clone()).collect();
        assert_eq!(drawn, ["1", "9", "10", "99", "99+"].map(badge).to_vec(), "five pictures: 100 and 250 are one, `99+`");
        assert_eq!(recorder.asked.last(), Some(&None), "and the last thing the button was told is to show none");
    }
}
