//! The window's own picture for the remark key (`remarks.rs`, `window.png`): what the window looks like at the moment the key is pressed, taken from the window and from nothing else.
//!
//! Only a build that can draw its window into a picture by itself has one. The build that a script runs (`offscreen`) draws the window with its own renderer, which works where the
//! window is hidden or the screen is locked. A build that is shipped has no such renderer, and the ways that the system gives to take the picture of a window are ones that may ask the
//! person for a permission: the app asks for the microphone alone (its plist and its entitlements say so, and `outbound_tests` keeps the code from naming the calls that would need more).
//! So there the piece is not kept, and `remark.txt` says why. Nothing here asks the system for anything, and a picture that says nothing (every pixel the same) is not kept either.
//!
//! The pixels are taken at the press of the key, on the window's thread, and written as a PNG afterwards, off it: the encoding is the slow part, and the person is waiting for the sheet.

use gpui_kit::{App, Task, Window};

/// Why a build that cannot draw its window by itself has no picture of it.
#[cfg(not(feature = "offscreen"))]
const NO_PICTURE: &str = "this build has no picture of its window that needs no permission of the person";

/// A picture of the window as it was drawn: its size in pixels and the pixels, four bytes each, red green blue and alpha, not premultiplied.
#[cfg(any(feature = "offscreen", test))]
pub struct Shot {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[cfg(any(feature = "offscreen", test))]
impl Shot {
    /// A picture that was taken, if it is one: it has pixels, as many as its size says, and they are not all the same. A window that was not drawn comes back empty or as one colour,
    /// and that is no picture of the window.
    pub fn checked(width: u32, height: u32, rgba: Vec<u8>) -> Result<Shot, String> {
        let wanted = (width as usize).checked_mul(height as usize).and_then(|pixels| pixels.checked_mul(4));
        if width == 0 || height == 0 || wanted != Some(rgba.len()) {
            return Err("the window gave back no picture of itself".to_string());
        }
        let first = [rgba[0], rgba[1], rgba[2], rgba[3]];
        if rgba.as_chunks::<4>().0.iter().all(|pixel| *pixel == first) {
            return Err("the picture of the window is blank".to_string());
        }
        Ok(Shot { width, height, rgba })
    }

    /// The picture as the bytes of a PNG file.
    pub fn into_png(self) -> Result<Vec<u8>, String> {
        let image = image::RgbaImage::from_raw(self.width, self.height, self.rgba).ok_or_else(|| "the pixels of the picture do not fit its size".to_string())?;
        let mut bytes = Vec::new();
        image.write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).map_err(|_| "the picture could not be made into a file".to_string())?;
        Ok(bytes)
    }

    /// How big the picture is, in pixels.
    #[cfg(test)]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }
}

/// The picture of the window as the bytes of a PNG, made off the window's thread. The reason, where there is none, goes after `not kept, because`.
#[cfg(feature = "offscreen")]
pub fn take(window: &Window, cx: &App) -> Task<Result<Vec<u8>, String>> {
    let shot = window.render_to_image().map_err(|_| "the window could not be drawn into a picture".to_string()).and_then(|image| Shot::checked(image.width(), image.height(), image.into_raw()));
    match shot {
        Ok(shot) => cx.background_executor().spawn(async move { shot.into_png() }),
        Err(why) => Task::ready(Err(why)),
    }
}

/// A build that is shipped draws no picture of its window by itself: the piece is told as missing.
#[cfg(not(feature = "offscreen"))]
pub fn take(_: &Window, _: &App) -> Task<Result<Vec<u8>, String>> {
    Task::ready(Err(NO_PICTURE.to_string()))
}

#[cfg(test)]
mod tests {
    use super::Shot;

    #[test]
    fn a_picture_of_one_colour_or_of_the_wrong_size_is_not_a_picture_of_the_window() {
        assert!(Shot::checked(2, 2, vec![7; 16]).err().expect("a picture of one colour is refused").contains("blank"));
        assert!(Shot::checked(0, 2, Vec::new()).is_err());
        assert!(Shot::checked(2, 2, vec![1; 12]).is_err(), "fewer pixels than the size says");
        assert!(Shot::checked(u32::MAX, u32::MAX, vec![1; 16]).is_err(), "a size that does not fit in a number is no size");
    }

    #[test]
    fn a_picture_that_has_something_in_it_is_a_png_that_reads_back_as_it_was() {
        let mut pixels = vec![0_u8; 3 * 2 * 4];
        pixels[0..4].copy_from_slice(&[255, 0, 0, 255]);
        pixels[20..24].copy_from_slice(&[0, 0, 255, 255]);
        let shot = Shot::checked(3, 2, pixels.clone()).unwrap();
        assert_eq!(shot.size(), (3, 2));
        let png = shot.into_png().unwrap();
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        let back = image::load_from_memory(&png).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (3, 2));
        assert_eq!(back.into_raw(), pixels);
    }
}
