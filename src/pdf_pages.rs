//! The pages of a PDF for the file viewer (`build57_viewer_pdf_csv`): which pages are laid out, how big each one is on the screen, which of them
//! are drawn now and which are let go of, and the drawing itself by the system's own library: on a Mac CoreGraphics (`CGPDFDocument`, which is what
//! Preview and Quick Look draw with) and on Windows `Windows.Data.Pdf` (`winrt`), so that no parser of a file that anyone may have written is added to the tree.
//!
//! A PDF is untrusted input and it is only RENDERED here. `CGContextDrawPDFPage` draws the page's own content: no link is followed, no form is
//! filled, no script runs, no annotation is drawn, and the file is read from bytes that the viewer held (`MOST_BYTES`), never by a path that this
//! module opens.
//!
//! What is decided has no window and no system library in it, so it builds in every shape and is tested everywhere: `pages_shown` (the page
//! count that is bounded), `fit` and `Layout` (the size of each page for the width of the viewer and the scale of the screen, and where each
//! stands in the column), `Layout::wanted` and `Layout::current` (which pages are near the view and which one the foot names), `to_drop`
//! (the small cache) and `Bitmap::to_bmp` (the pixels as a file that GPUI can decode, because the one crate that could hold raw pixels,
//! `image`, is in the tree only for the scripted build). The drawing (`Pdf`) is under `cfg(all(feature = "gui", target_os = "macos"))` (`system`) and
//! `cfg(all(feature = "gui", windows))` (`winrt`, whose calls are declared by hand too, as its own comment says).
//!
//! `core-graphics` 0.25 has the bitmap context, the data provider, the colour space and the geometry types, and none of the PDF calls. These are
//! declared by hand in `system` and each is named with its header (all of them are in the CoreGraphics framework, `CoreGraphics.framework/Headers/`):
//! - `CGPDFDocument.h`: `CGPDFDocumentCreateWithProvider`, `CGPDFDocumentRelease`, `CGPDFDocumentGetNumberOfPages`, `CGPDFDocumentGetPage`,
//!   `CGPDFDocumentIsEncrypted`, `CGPDFDocumentIsUnlocked`, `CGPDFDocumentUnlockWithPassword` (only with the empty password: a file that wants a
//!   password is told so, and none is ever asked for).
//! - `CGPDFPage.h`: `CGPDFPageGetBoxRect`, `CGPDFPageGetRotationAngle`, `CGPDFPageGetDrawingTransform`.
//! - `CGContext.h`: `CGContextDrawPDFPage`.

use std::ops::Range;

/// The most pages of a file that are laid out; a file with more has the rest told in one line.
pub const MOST_PAGES: usize = 50;
/// The most bytes of a PDF that are read (the file is held in memory for as long as the viewer shows it).
pub const MOST_BYTES: u64 = 128 << 20;
/// The most pages kept drawn at once (a page of a wide viewer is a few MB of pixels).
pub const MOST_KEPT: usize = 6;
/// The room round each page and between two pages, in points.
pub const GAP: f32 = 16.0;
/// The widest a page is drawn, in points: a viewer wider than this keeps the page at this width, in its middle.
pub const MAX_WIDTH: f32 = 1200.0;
/// The tallest a page is drawn, in points: a page that would be taller (a strip, or a drawing of a whole street) is drawn narrower.
pub const MAX_HEIGHT: f32 = 12_000.0;
/// The longest side of a bitmap, in pixels, and the most pixels in one (four bytes each while it is drawn).
pub const MAX_EDGE: u32 = 8192;
pub const MAX_PIXELS: u64 = 16 << 20;
/// The size that a page gets when the file does not say one that is possible: a US Letter, in points.
const LETTER: PageSize = PageSize { width: 612.0, height: 792.0 };

/// How many pages of a file with `total` pages are shown, and how many are left out.
pub fn pages_shown(total: usize) -> (usize, usize) {
    let shown = total.min(MOST_PAGES);
    (shown, total - shown)
}

/// A page's size in points, as the file says it (the crop box, turned by the page's own rotation).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSize {
    pub width: f32,
    pub height: f32,
}

impl PageSize {
    /// The size of a page that can be drawn: the one it has when both sides are numbers of at least one point, else a Letter.
    pub fn sane(self) -> PageSize {
        let fine = |side: f32| side.is_finite() && (1.0..=1.0e7).contains(&side);
        if fine(self.width) && fine(self.height) { self } else { LETTER }
    }
}

/// A page as it is laid out: its size on the screen, in points, and the size of the bitmap that is drawn for it, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fit {
    pub width: f32,
    pub height: f32,
    pub px_w: u32,
    pub px_h: u32,
}

/// The size of a page that is drawn `room` points wide (no wider than `MAX_WIDTH`) on a screen of `scale` pixels to the point: the height follows the
/// page's own shape, a page that would be taller than `MAX_HEIGHT` is drawn narrower, and the bitmap is held to `MAX_EDGE` and `MAX_PIXELS` (a
/// page that asks for more is drawn with fewer pixels than the screen has, which is a softer page and never a crash).
pub fn fit(page: PageSize, room: f32, scale: f32) -> Fit {
    let page = page.sane();
    let scale = if scale.is_finite() { scale.clamp(1.0, 4.0) } else { 1.0 };
    let mut width = if room.is_finite() { room.clamp(1.0, MAX_WIDTH) } else { 1.0 };
    let mut height = width * page.height / page.width;
    if height > MAX_HEIGHT {
        width = (width * MAX_HEIGHT / height).max(1.0);
        height = MAX_HEIGHT;
    }
    let (width, height) = (width.round().max(1.0), height.round().max(1.0));
    let (mut px_w, mut px_h) = ((width * scale).round().max(1.0), (height * scale).round().max(1.0));
    let squeeze = (MAX_EDGE as f32 / px_w).min(MAX_EDGE as f32 / px_h).min((MAX_PIXELS as f32 / (px_w * px_h)).sqrt()).min(1.0);
    if squeeze < 1.0 {
        px_w = (px_w * squeeze).floor().max(1.0);
        px_h = (px_h * squeeze).floor().max(1.0);
    }
    Fit { width, height, px_w: px_w as u32, px_h: px_h as u32 }
}

/// The pages of a file in a column: each page's size on the screen and where it stands, from the top of the column.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub fits: Vec<Fit>,
    pub tops: Vec<f32>,
    /// The height of the whole column, with the room at its top and its foot.
    pub height: f32,
}

impl Layout {
    /// The column of `sizes` for a viewer that has `room` points for a page, on a screen of `scale` pixels to the point.
    pub fn of(sizes: &[PageSize], room: f32, scale: f32) -> Layout {
        let mut fits = Vec::with_capacity(sizes.len());
        let mut tops = Vec::with_capacity(sizes.len());
        let mut at = GAP;
        for size in sizes {
            let one = fit(*size, room, scale);
            tops.push(at);
            at += one.height + GAP;
            fits.push(one);
        }
        Layout { fits, tops, height: at }
    }

    /// The pages that are drawn now: those that meet the view (`top` points down the column, `view` points tall) and a quarter of a view
    /// above and below it, so that a page is ready a little before the scroll reaches it. The pages stand one under the other, so these are one run.
    pub fn wanted(&self, top: f32, view: f32) -> Range<usize> {
        let (from, to) = (top - view * 0.25, top + view * 1.25);
        let first = (0..self.fits.len()).find(|ix| self.tops[*ix] + self.fits[*ix].height >= from);
        match first {
            None => 0..0,
            Some(first) => {
                let end = (first..self.fits.len()).find(|ix| self.tops[*ix] > to).unwrap_or(self.fits.len());
                first..end
            }
        }
    }

    /// The page that the foot names (`Page 3 of 12`): the one that holds the middle of the view, or the last one above it when the middle is between two.
    pub fn current(&self, top: f32, view: f32) -> usize {
        let middle = top + view / 2.0;
        (0..self.fits.len()).rev().find(|ix| self.tops[*ix] <= middle).unwrap_or(0)
    }
}

/// The drawn pages to let go of: those out of `wanted`, the one drawn longest ago first (`order` is the pages that are kept, oldest first), until
/// no more than `MOST_KEPT` are kept. A page that is wanted is never let go of, and a few pages out of sight stay for the scroll that goes back.
pub fn to_drop(order: &[usize], wanted: &Range<usize>) -> Vec<usize> {
    let mut over = order.len().saturating_sub(MOST_KEPT);
    let mut drop = Vec::new();
    for page in order {
        if over == 0 {
            break;
        }
        if !wanted.contains(page) {
            drop.push(*page);
            over -= 1;
        }
    }
    drop
}

/// The pixels of a page: `width` by `height`, four bytes each (blue, green, red and one that is not used), the top row first, and no row padded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Bitmap {
    pub width: u32,
    pub height: u32,
    pub bgrx: Vec<u8>,
}

impl Bitmap {
    /// The pixels as a BMP file of 24 bits, rows from the top: what GPUI decodes into a picture (`gpui_kit::Image`). None for a bitmap that is
    /// empty, whose bytes are not `width` x `height` x 4, or that is too large for a BMP file to say (4 GB).
    pub fn to_bmp(&self) -> Option<Vec<u8>> {
        let (width, height) = (self.width as usize, self.height as usize);
        // Every size is worked out with a check, and the size of the file before anything is made for it: a width and a height that are no size of any bitmap (the two of a damaged page, as
        // large as a `u32` goes) are not a bitmap, and that is said, where a product that does not fit would stop the program, or wrap round to the size of the bytes that are there.
        if width == 0 || height == 0 || width.checked_mul(height)?.checked_mul(4)? != self.bgrx.len() {
            return None;
        }
        let row = width.checked_mul(3)?.checked_add(3)? & !3;
        let data = row.checked_mul(height)?;
        let size = u32::try_from(data.checked_add(54)?).ok()?;
        let mut out = Vec::with_capacity(size as usize);
        out.extend_from_slice(b"BM");
        out.extend_from_slice(&size.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&54u32.to_le_bytes());
        out.extend_from_slice(&40u32.to_le_bytes());
        out.extend_from_slice(&i32::try_from(width).ok()?.to_le_bytes());
        // A negative height says that the rows run from the top, as the bitmap's do.
        out.extend_from_slice(&(-i32::try_from(height).ok()?).to_le_bytes());
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&24u16.to_le_bytes());
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&u32::try_from(data).ok()?.to_le_bytes());
        out.extend_from_slice(&[0; 16]);
        let pad = row - width * 3;
        for line in self.bgrx.chunks_exact(width * 4) {
            for pixel in line.as_chunks::<4>().0 {
                out.extend_from_slice(&pixel[..3]);
            }
            out.resize(out.len() + pad, 0);
        }
        Some(out)
    }
}

/// Whether the bytes begin as a PDF does: `%PDF-` within the first 1,024 bytes (a reader of PDFs allows a little in front of it, and so does this one).
pub fn has_header(bytes: &[u8]) -> bool {
    bytes[..bytes.len().min(1024)].windows(5).any(|window| window == b"%PDF-")
}

/// Whether a file is named as a PDF: its name ends in `.pdf`, in any capitals (`REPORT.PDF` is one, `pdf` and `a.pdf.txt` are not).
pub fn is_pdf_name(path: &std::path::Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("pdf"))
}

/// Why a file that is named as a PDF is not shown as pages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trouble {
    /// It wants a password (the file is encrypted and the empty password does not open it). Only CoreGraphics and `Windows.Data.Pdf` say so.
    #[cfg(any(target_os = "macos", windows, test))]
    Locked,
    /// It is not a PDF that the system can read, or it has no page.
    Damaged,
}

/// Whether this build can draw a PDF at all: on a Mac with a window (CoreGraphics) and on Windows with one (`Windows.Data.Pdf`), yes; anywhere else the viewer
/// does not offer pages and a `.pdf` is read as any file.
pub const CAN_DRAW: bool = cfg!(all(feature = "gui", any(target_os = "macos", windows)));

#[cfg(all(feature = "gui", target_os = "macos"))]
pub use system::Pdf;
#[cfg(all(windows, any(feature = "gui", test)))]
pub use winrt::Pdf;
#[cfg(all(feature = "gui", not(any(target_os = "macos", windows))))]
pub use stand_in::Pdf;

/// Takes the system's drawing out of the process now, if the last page left it there for the next one: on Windows the DLL of `Windows.Data.Pdf` stays in the process for a second after a
/// page (b2559), and a process that ends with it in ends in the graphics driver. Called when the window quits; nothing on a system whose drawing is not kept.
#[cfg(feature = "gui")]
pub fn leave() {
    #[cfg(windows)]
    winrt::leave();
}

/// What stands where there is a window and neither CoreGraphics nor `Windows.Data.Pdf`: a `Pdf` that nothing makes (`CAN_DRAW` is false, so the viewer never
/// asks), so that the code that holds one is the same on every system. A build with no window has no viewer, so it has no `Pdf` at all (a name that nothing
/// uses is a warning there).
#[cfg(all(feature = "gui", not(any(target_os = "macos", windows))))]
mod stand_in {
    use super::{Bitmap, PageSize, Trouble};
    use std::sync::Arc;

    #[derive(Debug)]
    pub struct Pdf;

    impl Pdf {
        pub fn open(_bytes: Arc<Vec<u8>>) -> Result<Pdf, Trouble> {
            Err(Trouble::Damaged)
        }

        pub fn total(&self) -> usize {
            0
        }

        pub fn sizes(&self) -> &[PageSize] {
            &[]
        }

        pub fn draw(&self, _index: usize, _px_w: u32, _px_h: u32) -> Option<Bitmap> {
            None
        }
    }
}

#[cfg(all(feature = "gui", target_os = "macos"))]
mod system {
    use super::{has_header, Bitmap, PageSize, Trouble, LETTER, MAX_EDGE, MAX_PIXELS, MOST_PAGES};
    use core_graphics::base::{kCGBitmapByteOrder32Little, kCGImageAlphaNoneSkipFirst};
    use core_graphics::color_space::{kCGColorSpaceSRGB, CGColorSpace};
    use core_graphics::context::{CGContext, CGContextRef, CGInterpolationQuality};
    use core_graphics::data_provider::{CGDataProvider, CGDataProviderRef};
    use core_graphics::geometry::{CGAffineTransform, CGPoint, CGRect, CGSize};
    use std::ffi::{c_char, c_void};
    use std::sync::{Arc, Mutex};

    /// `CGPDFDocumentRef` and `CGPDFPageRef` (CGPDFDocument.h, CGPDFPage.h): opaque, so a pointer is all that is held.
    type DocumentRef = *mut c_void;
    type PageRef = *mut c_void;
    /// `kCGPDFCropBox` of `CGPDFBox` (CGPDFPage.h): the box that a reader shows, the media box where the page has no other.
    const CROP_BOX: i32 = 1;

    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        // CGPDFDocument.h
        fn CGPDFDocumentCreateWithProvider(provider: core_graphics::sys::CGDataProviderRef) -> DocumentRef;
        fn CGPDFDocumentRelease(document: DocumentRef);
        fn CGPDFDocumentGetNumberOfPages(document: DocumentRef) -> usize;
        fn CGPDFDocumentGetPage(document: DocumentRef, page_number: usize) -> PageRef;
        fn CGPDFDocumentIsEncrypted(document: DocumentRef) -> bool;
        fn CGPDFDocumentIsUnlocked(document: DocumentRef) -> bool;
        fn CGPDFDocumentUnlockWithPassword(document: DocumentRef, password: *const c_char) -> bool;
        // CGPDFPage.h
        fn CGPDFPageGetBoxRect(page: PageRef, box_kind: i32) -> CGRect;
        fn CGPDFPageGetRotationAngle(page: PageRef) -> i32;
        fn CGPDFPageGetDrawingTransform(page: PageRef, box_kind: i32, rect: CGRect, rotate: i32, preserve_aspect_ratio: bool) -> CGAffineTransform;
        // CGContext.h
        fn CGContextDrawPDFPage(context: core_graphics::sys::CGContextRef, page: PageRef);
    }

    /// The document that CoreGraphics holds, released with it. A page that this gives out is owned by it and is used only while `Pdf::raw` is locked.
    struct Raw(DocumentRef);

    // A CGPDFDocument is used from one thread at a time (every use holds the Mutex of `Pdf`), which is what Quartz asks for.
    unsafe impl Send for Raw {}

    impl Drop for Raw {
        fn drop(&mut self) {
            unsafe { CGPDFDocumentRelease(self.0) }
        }
    }

    /// An open PDF: how many pages it has, how big the first `MOST_PAGES` of them are, and the way to draw one of them.
    pub struct Pdf {
        raw: Mutex<Raw>,
        total: usize,
        sizes: Vec<PageSize>,
    }

    impl std::fmt::Debug for Pdf {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.debug_struct("Pdf").field("total", &self.total).field("sizes", &self.sizes.len()).finish()
        }
    }

    /// The raw pointer of a data provider, without the trait that `core-graphics` keeps to itself (the cast `foreign-types` makes: `src/screen.rs` does the
    /// same for an event).
    fn raw_provider(provider: &CGDataProvider) -> core_graphics::sys::CGDataProviderRef {
        (&**provider as *const CGDataProviderRef) as core_graphics::sys::CGDataProviderRef
    }

    fn raw_context(context: &CGContext) -> core_graphics::sys::CGContextRef {
        (&**context as *const CGContextRef) as core_graphics::sys::CGContextRef
    }

    impl Pdf {
        /// Opens a PDF held in `bytes`, with no password. A file that is not one, that has no page or that CoreGraphics cannot read is `Damaged`; one that
        /// is encrypted and is not opened by the empty password is `Locked`.
        pub fn open(bytes: Arc<Vec<u8>>) -> Result<Pdf, Trouble> {
            if !has_header(&bytes) {
                return Err(Trouble::Damaged);
            }
            let provider = CGDataProvider::from_buffer(bytes);
            let document = unsafe { CGPDFDocumentCreateWithProvider(raw_provider(&provider)) };
            if document.is_null() {
                return Err(Trouble::Damaged);
            }
            let raw = Raw(document);
            unsafe {
                if CGPDFDocumentIsEncrypted(raw.0) && !CGPDFDocumentIsUnlocked(raw.0) && !CGPDFDocumentUnlockWithPassword(raw.0, c"".as_ptr()) {
                    return Err(Trouble::Locked);
                }
            }
            let total = unsafe { CGPDFDocumentGetNumberOfPages(raw.0) };
            if total == 0 {
                return Err(Trouble::Damaged);
            }
            let sizes = (0..total.min(MOST_PAGES)).map(|index| unsafe { page_size(raw.0, index) }).collect();
            Ok(Pdf { raw: Mutex::new(raw), total, sizes })
        }

        /// How many pages the file has (all of them, not only those that are shown).
        pub fn total(&self) -> usize {
            self.total
        }

        /// The sizes of the first `MOST_PAGES` pages.
        pub fn sizes(&self) -> &[PageSize] {
            &self.sizes
        }

        /// Draws page `index` (from 0) on white paper into `px_w` x `px_h` pixels, fitted to them. None for a page that is not there, for a size that is
        /// not within `MAX_EDGE` and `MAX_PIXELS`, and for a page that CoreGraphics does not give.
        pub fn draw(&self, index: usize, px_w: u32, px_h: u32) -> Option<Bitmap> {
            if index >= self.sizes.len() || px_w == 0 || px_h == 0 || px_w > MAX_EDGE || px_h > MAX_EDGE || u64::from(px_w) * u64::from(px_h) > MAX_PIXELS {
                return None;
            }
            let guard = self.raw.lock().ok()?;
            let page = unsafe { CGPDFDocumentGetPage(guard.0, index + 1) };
            if page.is_null() {
                return None;
            }
            let (width, height) = (px_w as usize, px_h as usize);
            // White all through: the paper, and the byte that is not used.
            let mut bgrx = vec![0xFF_u8; width * height * 4];
            let space = unsafe { CGColorSpace::create_with_name(kCGColorSpaceSRGB) }.unwrap_or_else(CGColorSpace::create_device_rgb);
            let context = CGContext::create_bitmap_context(
                Some(bgrx.as_mut_ptr() as *mut c_void),
                width,
                height,
                8,
                width * 4,
                &space,
                kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little,
            );
            context.set_interpolation_quality(CGInterpolationQuality::CGInterpolationQualityHigh);
            // CGPDFPageGetDrawingTransform turns and moves a page into a rectangle but never makes it larger (a page asked into a rectangle bigger
            // than itself keeps its own size in the corner), so the page is asked into a rectangle of its own size, as it is shown, and the whole
            // is then scaled to the pixels, one scale for each side so that no sliver of the bitmap is left unpainted by a rounding.
            unsafe {
                let (natural_w, natural_h) = natural_size(page);
                if !(natural_w.is_finite() && natural_h.is_finite() && natural_w >= 1.0 && natural_h >= 1.0) {
                    return None;
                }
                let own = CGRect::new(&CGPoint::new(0.0, 0.0), &CGSize::new(natural_w, natural_h));
                context.scale(f64::from(px_w) / natural_w, f64::from(px_h) / natural_h);
                context.concat_ctm(CGPDFPageGetDrawingTransform(page, CROP_BOX, own, 0, true));
                CGContextDrawPDFPage(raw_context(&context), page);
            }
            // The context points into the buffer: it is let go of before the buffer is given away.
            drop(context);
            Some(Bitmap { width: px_w, height: px_h, bgrx })
        }
    }

    /// The size of a page as it is shown, in points: its crop box turned by the page's own rotation.
    unsafe fn natural_size(page: PageRef) -> (f64, f64) {
        let (rect, angle) = unsafe { (CGPDFPageGetBoxRect(page, CROP_BOX), CGPDFPageGetRotationAngle(page)) };
        let (width, height) = (rect.size.width.abs(), rect.size.height.abs());
        if angle.rem_euclid(360) % 180 == 90 { (height, width) } else { (width, height) }
    }

    /// The size of page `index` (from 0) in points, or a Letter where the file gives no page or no size.
    unsafe fn page_size(document: DocumentRef, index: usize) -> PageSize {
        let page = unsafe { CGPDFDocumentGetPage(document, index + 1) };
        if page.is_null() {
            return LETTER;
        }
        let (width, height) = unsafe { natural_size(page) };
        PageSize { width: width as f32, height: height as f32 }.sane()
    }
}

/// The drawing on Windows, by `Windows.Data.Pdf`: the Windows Runtime class that the system gives its apps to draw a PDF with (it is in Windows 10 and 11, so no parser is
/// added; like CoreGraphics it only renders). The tree has no crate that holds the Windows Runtime (`windows` is in it for GPUI alone), so the calls are written out by hand,
/// as `windows.rs` does for the monitors: an interface is a pointer to a pointer to a table of functions and a call is the function at its place in the table (`com!`; the
/// places and identifiers are those of `Windows.Data.Pdf.winmd`, in the order that the `windows` crate's `Windows/Data/Pdf/mod.rs` lists them). Each call makes the document of
/// its own out of the file's bytes, in a stream over memory, and lets it go at its end (`Apartment` says why); a page is drawn as a BMP (the one format with no decoder to add)
/// into another stream and read back.
#[cfg(all(windows, any(feature = "gui", test)))]
mod winrt {
    use super::{has_header, Bitmap, PageSize, Trouble, LETTER, MAX_EDGE, MAX_PIXELS, MOST_PAGES};
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::sync::Arc;
    use std::{ffi::c_void, ptr::null_mut, time::{Duration, Instant}};

    type Hr = i32;
    type Ptr = *mut c_void;
    #[repr(C)]
    struct Guid(u32, u16, u16, [u8; 8]);

    // `IPdfDocumentStatics`, `IPdfPageRenderOptions`, `IAsyncInfo`, `IRandomAccessStream`, and the BMP encoder (`GUID_ContainerFormatBmp`): what a page is written as.
    const STATICS: Guid = Guid(0x433a_0b5f, 0xc007, 0x4788, [0x90, 0xf2, 0x08, 0x14, 0x3d, 0x92, 0x25, 0x99]);
    const OPTIONS: Guid = Guid(0x3c98_056f, 0xb7cf, 0x4c29, [0x9a, 0x04, 0x52, 0xd9, 0x02, 0x67, 0xf4, 0x25]);
    const ASYNC_INFO: Guid = Guid(0x36, 0, 0, [0xc0, 0, 0, 0, 0, 0, 0, 0x46]);
    const STREAM: Guid = Guid(0x905a_0fe1, 0xbc53, 0x11df, [0x8c, 0x49, 0x00, 0x1e, 0x4f, 0xc6, 0x86, 0xda]);
    const BMP: Guid = Guid(0x69be_8bb4, 0xd66d, 0x47c8, [0x86, 0x5a, 0xed, 0x15, 0x89, 0x43, 0x37, 0x82]);
    /// What a document that wants a password fails to load with (`HRESULT_FROM_WIN32(ERROR_INVALID_PASSWORD)`; none is given, as on a Mac), and any other failure.
    const INVALID_PASSWORD: Hr = 0x8007_052B_u32 as i32;
    const E_FAIL: Hr = 0x8000_4005_u32 as i32;

    #[link(name = "runtimeobject")]
    unsafe extern "system" {
        fn RoInitialize(kind: i32) -> Hr;
        fn RoUninitialize();
        fn RoGetActivationFactory(class: Ptr, iid: *const Guid, factory: *mut Ptr) -> Hr;
        fn RoActivateInstance(class: Ptr, instance: *mut Ptr) -> Hr;
        fn WindowsCreateString(source: *const u16, length: u32, string: *mut Ptr) -> Hr;
        fn WindowsDeleteString(string: Ptr) -> Hr;
    }
    #[link(name = "ole32")]
    unsafe extern "system" {
        fn CreateStreamOnHGlobal(global: Ptr, delete_on_release: i32, stream: *mut Ptr) -> Hr;
        fn CoFreeUnusedLibrariesEx(unload_delay: u32, reserved: u32) -> Hr;
    }
    #[link(name = "shcore")]
    unsafe extern "system" {
        fn CreateRandomAccessStreamOverStream(stream: Ptr, options: i32, iid: *const Guid, out: *mut Ptr) -> Hr;
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleW(name: *const u16) -> Ptr;
    }

    /// Whether the DLL of the system's drawing is in this process now (`GetModuleHandleW` finds a loaded module by its name and takes no reference to it).
    fn engine_loaded() -> bool {
        let name: Vec<u16> = "Windows.Data.Pdf.dll".encode_utf16().chain(Some(0)).collect();
        // SAFETY: a name that ends with a NUL, read here and not kept.
        !unsafe { GetModuleHandleW(name.as_ptr()) }.is_null()
    }

    /// Calls the function at place `$place` of the table of the interface at `$object`, in an `unsafe` block of the caller. The arguments are given as `value => Type`, the
    /// types that the function is declared with; the result is its HRESULT. A table begins with IUnknown's three functions (`QueryInterface`, `AddRef`, `Release`) and a
    /// Windows Runtime interface adds IInspectable's three, so the first of its own is at 6.
    macro_rules! com {
        ($object:expr, $place:expr $(, $arg:expr => $ty:ty)* $(,)?) => {{
            let object: Ptr = $object;
            let call = std::mem::transmute_copy::<usize, unsafe extern "system" fn(Ptr $(, $ty)*) -> Hr>(&*(*(object as *const *const usize)).add($place));
            call(object $(, $arg)*)
        }};
    }

    /// An interface pointer that this owns a reference to, let go of with it. It is made and let go of within one call, on the thread that makes it (see `Apartment`).
    struct Com(Ptr);

    impl Drop for Com {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `Release`, the third function of every table, on a reference that this owns.
                let _ = unsafe { com!(self.0, 2) };
            }
        }
    }

    impl Com {
        /// The owner of what a call wrote, when it did not fail and wrote something. A call that failed owns nothing, so what is in `out` is not let go of (an owner that is made and then
        /// not returned lets go of it when it is dropped, which `then_some` does with the one it was given).
        fn of(hr: Hr, out: Ptr) -> Option<Com> {
            if hr >= 0 && !out.is_null() { Some(Com(out)) } else { None }
        }

        /// Another interface of the same object (`QueryInterface`, the first function of every table).
        fn query(&self, iid: &Guid) -> Option<Com> {
            let mut out = null_mut();
            // SAFETY: the call takes an identifier and writes a pointer.
            Com::of(unsafe { com!(self.0, 0, iid => *const Guid, &mut out => *mut Ptr) }, out)
        }
    }

    /// The Windows Runtime, entered for the length of one call on the thread that makes this (`RoInitialize` with `RO_INIT_MULTITHREADED`) and left when it is let go of
    /// (`RoUninitialize`). The DLLs that nothing holds any more are unloaded (`CoFreeUnusedLibrariesEx`) when no call has come for `QUIET`, and at the end of the process (`leave`),
    /// so that the system's drawing is not in the process while no page is being drawn for long. It matters at the end of the process: the drawing makes a Direct3D device that lives as long as its DLL is loaded, and a process that ends with the DLL
    /// still loaded ends in the graphics driver, which waits for threads of its own that `ExitProcess` has already stopped. Measured with an Intel driver, on a window that
    /// had drawn one page: the window was gone and the process stood at one core's worth of CPU for good (`Stop-Process` did not end it); letting go of every object and
    /// leaving the Runtime did not change that, and unloading the DLL did: the window then ended in a tenth of a second, with code 0.
    ///
    /// Only one call at a time is in the drawing (`ENGINE` is held until the end of it), because calls that overlap leave the DLL in: in 4 of 40 runs of a test in which eight
    /// threads drew twenty pages each, a sweep that came while another call still held an object found the DLL in use, and no later one came before the process ended, which
    /// then ended in the driver (`no_call_leaves_the_systems_drawing_in_the_process…`). Called one at a time, the DLL was gone after the first sweep every time (25 of 25),
    /// at a price of some 75 ms a call, for loading it again: which is why it is not paid at the end of each call but once for the pages of a burst, as the rest of this says (b2559). On a
    /// thread that is of the other kind already (a window's) `RoInitialize` fails, nothing is entered or left, and the call goes on in the apartment that the thread has. Made first in a
    /// function, so that it is let go of last.
    struct Apartment {
        entered: bool,
        _gate: std::sync::MutexGuard<'static, ()>,
    }

    /// Held by the one call that is in the system's drawing (see `Apartment`). The lock of `KEPT` is taken after this one, never before it.
    static ENGINE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// How many times the system is asked to unload the DLL at one sweep, with 5 ms between, when the first does not (it did every time that was measured).
    const UNLOAD_TRIES: u32 = 10;

    /// How long the DLL stays in the process after the last call that used it (b2559). A turn of a page brings in two, and a scroll through a document brings in one after another, each
    /// within a second of the one before: the DLL, and the Direct3D device that it makes, are loaded once for them all, and not again for each page (that was 35 ms of 75 for a page).
    /// After a second with no call the DLL is taken out of the process, so that the PC does not carry it while the viewer is only being read.
    ///
    /// Measured on the PC of the Intel driver with `CURSIO_PDF_TURNS=30` (`a_page_turn_is_timed_step_by_step…`, a Letter page in a viewer 700 points wide, medians in milliseconds): a page (`draw` and its
    /// BMP) took 123 at 150 per cent and 201 at 200 with the DLL taken out at the end of each call (19.7 and 25.4 to leave, 7.6 and 9.8 to load it again), and 54 and 91 with it kept for the
    /// burst; three pages one after another (`draw` only) took 342 and 455, and 88 and 135.
    const QUIET: Duration = Duration::from_secs(1);

    /// The longest that `leave` waits for a call that is in the drawing (a page takes a tenth of a second; a window that is closing waits no longer than this for one).
    const LEAVE_WAITS: Duration = Duration::from_secs(3);

    /// The longest that a call waits for its turn in the drawing. A call into the system that does not come back holds the turn for good, and the calls that come after it were
    /// held up with it for good: now each gives up after this, and the page is not drawn (a page that the engine does not give, a file that it does not open: what the viewer
    /// says of those already), and the turn is the next call's again when the call that held it comes back. A page takes a tenth of a second and `finish` gives up after a minute, so
    /// this is long for the pages that are lined up behind one that is slow, and short of a window that is waiting for ever.
    const TURN_WAITS: Duration = Duration::from_secs(30);

    #[cfg(test)]
    thread_local! {
        /// What a test says the wait for the turn is, on its own thread: a test of a call that never answers cannot wait for half a minute, and what it says of its own thread is
        /// not what the calls of the other tests (on theirs) meet.
        static TEST_TURN_WAITS: std::cell::Cell<Option<Duration>> = const { std::cell::Cell::new(None) };
    }

    #[cfg(not(test))]
    fn turn_waits() -> Duration {
        TURN_WAITS
    }

    #[cfg(test)]
    fn turn_waits() -> Duration {
        TEST_TURN_WAITS.with(std::cell::Cell::get).unwrap_or(TURN_WAITS)
    }

    /// What the tests say the quiet time is, in milliseconds: none, so that a test that asks what a call leaves in the process finds what a call always left (the DLL gone at its end),
    /// unless it takes `Stays` for its length.
    #[cfg(test)]
    static TEST_QUIET_MS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

    #[cfg(not(test))]
    fn quiet() -> Duration {
        QUIET
    }

    #[cfg(test)]
    fn quiet() -> Duration {
        Duration::from_millis(TEST_QUIET_MS.load(Ordering::Relaxed))
    }

    /// What is known of the DLL between calls: whether a call has ended that left it in the process (`loaded`), when the last one ended, and whether a thread is waiting to take it out.
    struct Kept {
        loaded: bool,
        ended: Option<Instant>,
        keeper: bool,
    }

    static KEPT: std::sync::Mutex<Kept> = std::sync::Mutex::new(Kept { loaded: false, ended: None, keeper: false });

    fn kept() -> std::sync::MutexGuard<'static, Kept> {
        // What it guards is three facts that are each written whole.
        KEPT.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The turn of the engine, waited for for `waits` at the most (a look every 5 ms): None where the call that holds it has not let go by then.
    fn engine_turn(waits: Duration) -> Option<std::sync::MutexGuard<'static, ()>> {
        let began = Instant::now();
        loop {
            match ENGINE.try_lock() {
                Ok(turn) => return Some(turn),
                // A call that panicked held it, and what it guards is nothing but the turn.
                Err(std::sync::TryLockError::Poisoned(poisoned)) => return Some(poisoned.into_inner()),
                Err(std::sync::TryLockError::WouldBlock) if began.elapsed() < waits => std::thread::sleep(Duration::from_millis(5)),
                Err(std::sync::TryLockError::WouldBlock) => return None,
            }
        }
    }

    impl Apartment {
        /// The entry to the Runtime in the turn of the engine; None where the turn was not given within `turn_waits()`.
        fn enter() -> Option<Apartment> {
            let gate = engine_turn(turn_waits())?;
            // SAFETY: `RoInitialize` is given `RO_INIT_MULTITHREADED`; S_OK and S_FALSE both count an entry that `RoUninitialize` leaves, a failure counts none.
            Some(Apartment { entered: unsafe { RoInitialize(1) } >= 0, _gate: gate })
        }
    }

    impl Drop for Apartment {
        fn drop(&mut self) {
            if !self.entered {
                return;
            }
            // SAFETY: leaves the entry that `enter` made, on the same thread.
            unsafe { RoUninitialize() };
            call_ended();
        }
    }

    /// Asks the system to unload the DLL, and again up to `UNLOAD_TRIES` times when it does not. The caller holds `ENGINE`: nothing is in the drawing while this goes on.
    fn unload() {
        for _ in 0..UNLOAD_TRIES {
            // SAFETY: asks the system to unload what nothing holds any more (it asks each DLL first).
            let _ = unsafe { CoFreeUnusedLibrariesEx(0, 0) };
            if !engine_loaded() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// The end of a call, with `ENGINE` still held: the DLL goes now where there is no quiet time, and else it is left for the next call, and a keeper thread takes it out when no call has
    /// come for the quiet time.
    fn call_ended() {
        if quiet().is_zero() {
            unload();
            return;
        }
        let mut now = kept();
        now.loaded = true;
        now.ended = Some(Instant::now());
        if now.keeper {
            return;
        }
        now.keeper = true;
        drop(now);
        leave_when_the_process_ends();
        if std::thread::Builder::new().name("pdf-keeper".to_string()).spawn(keep).is_err() {
            // No thread to wait with: this call is the one that lets it go, as every call did before the DLL stayed.
            let mut now = kept();
            now.keeper = false;
            now.loaded = false;
            unload();
        }
    }

    /// The thread that takes the DLL out of the process when no call has come for the quiet time. It ends when it has (the next call that leaves the DLL in starts another).
    fn keep() {
        loop {
            let wait = {
                let mut now = kept();
                match now.ended.filter(|_| now.loaded) {
                    Some(ended) => quiet().saturating_sub(ended.elapsed()),
                    None => {
                        now.keeper = false;
                        return;
                    }
                }
            };
            if !wait.is_zero() {
                std::thread::sleep(wait);
                continue;
            }
            // Quiet: the turn of the engine is waited for (a call that is in the drawing holds it), as long as a call waits for it, and the time is looked at again, for a call that ended
            // meanwhile has begun it anew.
            let Some(_turn) = engine_turn(turn_waits()) else {
                // Whoever holds the turn has not let go: this thread does not wait behind it for good. The next call that ends starts another keeper, and `leave` takes the DLL out at the
                // end of the process if the call has come back by then. (The turn is not held here, so `KEPT` is taken without it.)
                kept().keeper = false;
                return;
            };
            let mut now = kept();
            if now.ended.is_some_and(|ended| ended.elapsed() < quiet()) {
                continue;
            }
            unload();
            now.loaded = false;
        }
    }

    /// Takes the DLL out of the process now, if a call left it in: when the window quits (`pdf_pages::leave`), when the process ends by `exit` (`leave_when_the_process_ends`), and at the end
    /// of a test that made it stay. A call that is in the drawing is waited for, for `LEAVE_WAITS` at the most.
    pub fn leave() {
        let Some(_turn) = engine_turn(LEAVE_WAITS) else { return };
        let mut now = kept();
        if now.loaded {
            now.loaded = false;
            unload();
        }
    }

    /// Makes `leave` run when the process ends by `exit` (and when `main` returns), once: a process that ends with the DLL in it ends in the graphics driver for good (`Apartment`), and now
    /// that the DLL stays for a second after a page, a process can end within that second.
    fn leave_when_the_process_ends() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        extern "C" fn at_exit() {
            leave();
        }
        // SAFETY: `at_exit` takes nothing and returns nothing; the locks that `leave` takes are got back from a poison, and what else it does is a call to the system.
        ONCE.call_once(|| unsafe {
            libc::atexit(at_exit);
        });
    }

    /// The factory of the runtime class `name` for the interface `iid` or, given none, a new object of the class (in an `Apartment`).
    fn class(name: &str, iid: Option<&Guid>) -> Option<Com> {
        let name: Vec<u16> = name.encode_utf16().collect();
        let (mut string, mut out) = (null_mut(), null_mut());
        // SAFETY: the string is made and let go of here, and the calls write only into `string` and `out`.
        let hr = unsafe {
            if WindowsCreateString(name.as_ptr(), name.len() as u32, &mut string) < 0 {
                return None;
            }
            let hr = match iid {
                Some(iid) => RoGetActivationFactory(string, iid, &mut out),
                None => RoActivateInstance(string, &mut out),
            };
            WindowsDeleteString(string);
            hr
        };
        Com::of(hr, out)
    }

    /// A stream of the Windows Runtime over memory of this process, and the COM stream under it that owns the memory (both are to be held): it holds `bytes` or, given
    /// none, is empty. `Write` and `Seek` (places 4 and 5 of IStream) put the bytes in and go back to the start.
    fn stream(bytes: &[u8]) -> Option<(Com, Com)> {
        let (mut memory, mut runtime, mut done) = (null_mut(), null_mut(), 0u32);
        // SAFETY: the calls write a stream, a count and a position, and the bytes are as many as the count says.
        unsafe {
            if CreateStreamOnHGlobal(null_mut(), 1, &mut memory) < 0 {
                return None;
            }
            let memory = Com(memory);
            let wrote = com!(memory.0, 4, bytes.as_ptr() => *const u8, u32::try_from(bytes.len()).ok()? => u32, &mut done => *mut u32);
            if wrote < 0 || done as usize != bytes.len() || com!(memory.0, 5, 0i64 => i64, 0u32 => u32, null_mut::<u64>() => *mut u64) < 0 {
                return None;
            }
            let hr = CreateRandomAccessStreamOverStream(memory.0, 0, &STREAM, &mut runtime);
            Com::of(hr, runtime).map(|runtime| (memory, runtime))
        }
    }

    /// What was written into a stream made by `stream(&[])`: `Seek` and `Read` (places 5 and 3 of IStream) go to the end, which is the size, back to the start, and read it.
    fn read_back(memory: &Com) -> Option<Vec<u8>> {
        let (mut end, mut done) = (0u64, 0u32);
        // SAFETY: the calls write a position and a count, and the buffer is as big as the size that the stream said.
        unsafe {
            let seek = |origin: u32, at: *mut u64| com!(memory.0, 5, 0i64 => i64, origin => u32, at => *mut u64);
            if seek(2, &mut end) < 0 || seek(0, null_mut()) < 0 {
                return None;
            }
            let mut file = vec![0u8; usize::try_from(end).ok().filter(|size| *size <= 1 << 30)?];
            if com!(memory.0, 3, file.as_mut_ptr() => *mut u8, file.len() as u32 => u32, &mut done => *mut u32) < 0 {
                return None;
            }
            file.truncate(done as usize);
            Some(file)
        }
    }

    /// Waits for an operation of the system to end (a look every millisecond, for a minute at most): Ok when it completed, else what it failed with.
    fn finish(operation: &Com) -> Result<(), Hr> {
        let info = operation.query(&ASYNC_INFO).ok_or(E_FAIL)?;
        let (start, mut status, mut code) = (Instant::now(), 0i32, E_FAIL);
        // SAFETY: `get_Status` (place 7 of IAsyncInfo) writes an `AsyncStatus` (0 started, 1 completed, 2 canceled, 3 failed) and `get_ErrorCode` (place 8) an HRESULT.
        unsafe {
            while com!(info.0, 7, &mut status => *mut i32) >= 0 && status == 0 && start.elapsed() < Duration::from_secs(60) {
                std::thread::sleep(Duration::from_millis(1));
            }
            match status {
                1 => Ok(()),
                3 if com!(info.0, 8, &mut code => *mut Hr) >= 0 => Err(code),
                _ => Err(E_FAIL),
            }
        }
    }

    /// Page `index` (from 0) of a document: `GetPage`, place 6 of IPdfDocument, takes the number of the page and writes the page.
    fn page(document: &Com, index: usize) -> Option<Com> {
        let mut out = null_mut();
        // SAFETY: as it says.
        Com::of(unsafe { com!(document.0, 6, index as u32 => u32, &mut out => *mut Ptr) }, out)
    }

    /// The size of a page in points: `Size` (place 10 of IPdfPage) writes the crop box's width and height, turned by the page's rotation, in pixels of a 96th of an inch
    /// (a point is a 72nd), kept to a hundredth of a point so that a 96th of 200 points as a float is the 200 that the file said.
    fn size_of_page(page: &Com) -> PageSize {
        let mut size = [0.0_f32; 2];
        // SAFETY: as it says.
        if unsafe { com!(page.0, 10, &mut size => *mut [f32; 2]) } < 0 {
            return LETTER;
        }
        PageSize { width: (size[0] * 75.0).round() / 100.0, height: (size[1] * 75.0).round() / 100.0 }.sane()
    }

    /// How many pixels the system makes of one that a page is asked for (the bits of an `f32`): 1.25 where the screen is at 125 percent, whatever scale the process has.
    /// No call says so, so it is learned from the pages that are drawn: the first is drawn twice, the second time with the right number.
    static SCALE: AtomicU32 = AtomicU32::new(0x3F80_0000);

    /// Page `page` drawn for `px_w` x `px_h` pixels on white paper (the background of `options`, a `PdfPageRenderOptions`): `put_DestinationWidth`, `put_DestinationHeight`
    /// and `put_BitmapEncoderId` (places 9, 11 and 17 of IPdfPageRenderOptions) take a number, a number and a GUID; `RenderWithOptionsToStreamAsync` (place 7 of IPdfPage) a stream.
    fn render(options: &Com, page: &Com, px_w: u32, px_h: u32) -> Option<Bitmap> {
        let (mut scale, mut drawn) = (f32::from_bits(SCALE.load(Ordering::Relaxed)), None);
        for _ in 0..2 {
            let ask = |pixels: u32| (pixels as f32 / scale).ceil().max(1.0) as u32;
            let (ask_w, ask_h) = (ask(px_w), ask(px_h));
            let (memory, runtime) = stream(&[])?;
            // SAFETY: as it says.
            let action = unsafe {
                if com!(options.0, 9, ask_w => u32) < 0 || com!(options.0, 11, ask_h => u32) < 0 || com!(options.0, 17, BMP => Guid) < 0 {
                    return None;
                }
                let mut action = null_mut();
                Com::of(com!(page.0, 7, runtime.0 => Ptr, options.0 => Ptr, &mut action => *mut Ptr), action)?
            };
            finish(&action).ok()?;
            let (bitmap, made_w) = from_bmp(&read_back(&memory)?, px_w, px_h)?;
            let seen = made_w as f32 / ask_w as f32;
            let sane = (0.25..=8.0).contains(&seen);
            // A request of a few pixels says the number only as far as it is rounded: it is drawn again with it, but it is not kept.
            if sane && ask_w >= 100 {
                SCALE.store(seen.to_bits(), Ordering::Relaxed);
            }
            drawn = Some(bitmap);
            if !sane || (seen - scale).abs() <= 0.01 * scale {
                break;
            }
            scale = seen;
        }
        drawn
    }

    /// The pixels of a BMP as the system writes one for a page (32 bits to a pixel, none compressed, rows from the bottom up or, for a negative height, from the top) as a bitmap
    /// of the `width` x `height` asked for (its top left corner on white paper, cut where larger and white where smaller), and the width that the BMP had.
    fn from_bmp(file: &[u8], width: u32, height: u32) -> Option<(Bitmap, u32)> {
        let word = |at: usize| Some(u32::from_le_bytes(file.get(at..at + 4)?.try_into().ok()?));
        let (start, made_w, made_h) = (word(10)? as usize, word(18)?, word(22)? as i32);
        let (rows, row) = (made_h.unsigned_abs() as usize, made_w as usize * 4);
        if !file.starts_with(b"BM") || file.get(28..34)? != [32, 0, 0, 0, 0, 0] || made_w == 0 || rows == 0 {
            return None;
        }
        let pixels = file.get(start..start.checked_add(row.checked_mul(rows)?)?)?;
        let (line, keep) = (width as usize * 4, row.min(width as usize * 4));
        let mut bgrx = vec![0xFF_u8; line * height as usize];
        for y in 0..rows.min(height as usize) {
            let from = if made_h > 0 { rows - 1 - y } else { y } * row;
            bgrx[y * line..][..keep].copy_from_slice(&pixels[from..][..keep]);
        }
        Some((Bitmap { width, height, bgrx }, made_w))
    }

    /// A document of the system loaded from the bytes of a file, and the two streams that it reads from (let go of in this order): made for one call and let go of at its end.
    struct Loaded {
        document: Com,
        _memory: Com,
        _runtime: Com,
    }

    /// Loads a PDF held in `bytes`, with no password: `Damaged` for a file that the system cannot read, `Locked` for one that wants a password. `LoadFromStreamAsync`
    /// (place 8 of IPdfDocumentStatics) takes a stream and writes the operation that loads the document, and `GetResults` (place 8 of IAsyncOperation) writes the
    /// document of an operation that completed.
    fn load(bytes: &[u8]) -> Result<Loaded, Trouble> {
        let statics = class("Windows.Data.Pdf.PdfDocument", Some(&STATICS)).ok_or(Trouble::Damaged)?;
        let (memory, runtime) = stream(bytes).ok_or(Trouble::Damaged)?;
        let (mut operation, mut document) = (null_mut(), null_mut());
        // SAFETY: as it says.
        let document = unsafe {
            if com!(statics.0, 8, runtime.0 => Ptr, &mut operation => *mut Ptr) < 0 {
                return Err(Trouble::Damaged);
            }
            let operation = Com(operation);
            if let Err(hr) = finish(&operation) {
                return Err(if hr == INVALID_PASSWORD { Trouble::Locked } else { Trouble::Damaged });
            }
            Com::of(com!(operation.0, 8, &mut document => *mut Ptr), document).ok_or(Trouble::Damaged)?
        };
        Ok(Loaded { document, _memory: memory, _runtime: runtime })
    }

    /// An open PDF: how many pages it has, how big the first `MOST_PAGES` of them are, and the file, which each `draw` loads for itself: no object of the system is held in
    /// between, and its DLL is in the process for a second after a call and no longer (see `Apartment`). `open` and `draw` wait for the system on the thread that calls them, which is one of the background and never a window's: the system's
    /// streams need the messages of that one, which are not read meanwhile.
    pub struct Pdf {
        bytes: Arc<Vec<u8>>,
        total: usize,
        sizes: Vec<PageSize>,
    }

    impl std::fmt::Debug for Pdf {
        fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            out.debug_struct("Pdf").field("bytes", &self.bytes.len()).field("total", &self.total).finish()
        }
    }

    impl Pdf {
        /// Opens a PDF held in `bytes`, with no password: `Damaged` for a file that is not one, has no page or cannot be read, `Locked` for one that wants a password.
        /// `PageCount` (place 7 of IPdfDocument) writes a number.
        pub fn open(bytes: Arc<Vec<u8>>) -> Result<Pdf, Trouble> {
            if !has_header(&bytes) {
                return Err(Trouble::Damaged);
            }
            // No turn within the wait: the engine is held by a call that does not come back, and the file is told as the engine tells one that it does not read.
            let Some(_apartment) = Apartment::enter() else { return Err(Trouble::Damaged) };
            let loaded = load(&bytes)?;
            let mut total = 0u32;
            // SAFETY: as it says.
            if unsafe { com!(loaded.document.0, 7, &mut total => *mut u32) } < 0 || total == 0 {
                return Err(Trouble::Damaged);
            }
            let total = total as usize;
            let sizes = (0..total.min(MOST_PAGES)).map(|index| page(&loaded.document, index).map_or(LETTER, |page| size_of_page(&page))).collect();
            Ok(Pdf { bytes, total, sizes })
        }

        /// How many pages the file has (all of them, not only those that are shown).
        pub fn total(&self) -> usize {
            self.total
        }

        /// The sizes of the first `MOST_PAGES` pages.
        pub fn sizes(&self) -> &[PageSize] {
            &self.sizes
        }

        /// Draws page `index` (from 0) on white paper into `px_w` x `px_h` pixels, fitted to them. None for a page that is not there, for a size that is not within
        /// `MAX_EDGE` and `MAX_PIXELS`, and for a page that the system does not give.
        pub fn draw(&self, index: usize, px_w: u32, px_h: u32) -> Option<Bitmap> {
            if index >= self.sizes.len() || px_w == 0 || px_h == 0 || px_w > MAX_EDGE || px_h > MAX_EDGE || u64::from(px_w) * u64::from(px_h) > MAX_PIXELS {
                return None;
            }
            let _apartment = Apartment::enter()?;
            let loaded = load(&self.bytes).ok()?;
            let page = page(&loaded.document, index)?;
            let options = class("Windows.Data.Pdf.PdfPageRenderOptions", None)?.query(&OPTIONS)?;
            render(&options, &page, px_w, px_h)
        }
    }

    #[cfg(test)]
    mod turn_tests;

    #[cfg(test)]
    mod drop_order_tests;

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A BMP file of 32 bits that has `pixels` (four bytes each, as written: the first row of a positive height is the bottom one).
        fn bmp(width: i32, height: i32, pixels: &[u8]) -> Vec<u8> {
            let mut file = b"BM".to_vec();
            file.extend_from_slice(&(54 + pixels.len() as u32).to_le_bytes());
            file.extend_from_slice(&[0; 4]);
            file.extend_from_slice(&54u32.to_le_bytes());
            file.extend_from_slice(&40u32.to_le_bytes());
            file.extend_from_slice(&width.to_le_bytes());
            file.extend_from_slice(&height.to_le_bytes());
            // One plane, 32 bits, no compression, and the five numbers that nothing here reads.
            file.extend_from_slice(&[1, 0, 32, 0, 0, 0, 0, 0]);
            file.extend_from_slice(&[0; 20]);
            file.extend_from_slice(pixels);
            file
        }

        #[test]
        fn a_bmp_of_the_system_is_turned_over_into_rows_from_the_top() {
            // Two pixels across and two down; the first row of the file is the bottom one.
            let (bottom, top) = ([1, 2, 3, 255, 4, 5, 6, 255], [7, 8, 9, 255, 10, 11, 12, 255]);
            let (up, made) = from_bmp(&bmp(2, 2, &[bottom, top].concat()), 2, 2).expect("a BMP of 32 bits is read");
            assert_eq!((up.width, up.height, made), (2, 2, 2));
            assert_eq!(up.bgrx, [top, bottom].concat(), "the top row comes first");
            // A negative height is a file whose rows run from the top, and they are kept as they are.
            assert_eq!(from_bmp(&bmp(2, -2, &[top, bottom].concat()), 2, 2).unwrap().0.bgrx, up.bgrx);
        }

        #[test]
        fn a_bmp_that_is_not_what_the_system_writes_is_not_read() {
            let pixels = [0u8; 16];
            assert!(from_bmp(&bmp(2, 2, &pixels), 2, 2).is_some());
            assert!(from_bmp(&bmp(2, 2, &pixels[..12]), 2, 2).is_none(), "a file that ends before its last pixel");
            assert!(from_bmp(&bmp(0, 2, &pixels), 2, 2).is_none() && from_bmp(&bmp(2, 0, &pixels), 2, 2).is_none());
            let mut other = bmp(2, 2, &pixels);
            other[28] = 24;
            assert!(from_bmp(&other, 2, 2).is_none(), "24 bits are not what a page is drawn in");
            other[28] = 32;
            other[30] = 3;
            assert!(from_bmp(&other, 2, 2).is_none(), "nor is a compressed file");
            assert!(from_bmp(b"BM", 2, 2).is_none() && from_bmp(&[], 2, 2).is_none());
            let mut tall = bmp(2, 2, &pixels);
            tall[22..26].copy_from_slice(&i32::MAX.to_le_bytes());
            assert!(from_bmp(&tall, 2, 2).is_none(), "a height that the file has no pixels for");
        }

        #[test]
        fn a_bitmap_a_pixel_off_is_made_the_size_asked_for_and_paper_stands_where_it_falls_short() {
            let red = |side: usize| [0, 0, 255, 255].repeat(side * side);
            let (cut, made) = from_bmp(&bmp(3, 3, &red(3)), 2, 2).unwrap();
            assert_eq!((made, cut.width, cut.height, cut.bgrx.len()), (3, 2, 2, 16));
            assert!(cut.bgrx.chunks(4).all(|pixel| pixel == [0, 0, 255, 255]), "what is cut off is the edge, and the rest is as it was");
            let (more, made) = from_bmp(&bmp(2, 2, &red(2)), 3, 3).unwrap();
            assert_eq!((made, more.width, more.height, more.bgrx.len()), (2, 3, 3, 36));
            let pixel = |x: usize, y: usize| more.bgrx[(y * 3 + x) * 4..][..4].to_vec();
            assert_eq!(pixel(1, 1), [0, 0, 255, 255]);
            assert_eq!([pixel(2, 0), pixel(0, 2), pixel(2, 2)], [[255; 4]; 3], "paper at the right edge and the foot");
        }

        #[test]
        fn one_call_at_a_time_is_in_the_systems_drawing() {
            // Calls that overlap leave the DLL of the drawing in the process, and a process that ends with it in ends in the graphics driver for good (`Apartment`).
            let pdf = Arc::new(Pdf::open(Arc::new(crate::pdf_pages::samples::red_left())).expect("a file of one page opens"));
            let turn = ENGINE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            let other = pdf.clone();
            let thread = std::thread::spawn(move || other.draw(0, 200, 100).is_some());
            // A page takes some 75 ms when it is not waiting.
            std::thread::sleep(Duration::from_millis(500));
            assert!(!thread.is_finished(), "a call went on in the drawing while another one held it");
            drop(turn);
            assert!(thread.join().unwrap(), "the page is drawn when its turn comes");
        }

        /// The tests that say what a call leaves in the process, or make the drawing stay between calls, take this first and hold it: what one does to the quiet time is what the calls
        /// of another meet.
        pub(super) fn alone() -> std::sync::MutexGuard<'static, ()> {
            static ALONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
            ALONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
        }

        /// For the length of a test: calls leave the drawing in the process for `quiet` (a test has none unless it asks, see `TEST_QUIET_MS`), and when this is let go of the drawing goes out.
        struct Stays;

        impl Stays {
            fn for_a_while(quiet: Duration) -> Stays {
                TEST_QUIET_MS.store(quiet.as_millis() as u64, Ordering::Relaxed);
                Stays
            }
        }

        impl Drop for Stays {
            fn drop(&mut self) {
                TEST_QUIET_MS.store(0, Ordering::Relaxed);
                leave();
            }
        }

        #[test]
        fn the_systems_drawing_stays_in_the_process_for_the_pages_of_a_burst_and_goes_when_the_burst_is_over() {
            // b2559: every call took the DLL out at its end, and the next page loaded it again (35 ms of the 75 that a page took). The pages of a burst each come within the quiet time of the
            // one before; the DLL goes when none has come for it, and `leave` takes it out at once (the end of the window, the end of the process).
            let _alone = alone();
            let pdf = Pdf::open(Arc::new(crate::pdf_pages::samples::red_left())).expect("a file of one page opens");
            let _stays = Stays::for_a_while(Duration::from_millis(600));
            for page in 0..3 {
                assert!(pdf.draw(0, 200, 100).is_some(), "page {page} is drawn");
                assert!(engine_loaded(), "page {page}: the DLL went out of the process at the end of the call, and the next page of the burst loads it again");
                std::thread::sleep(Duration::from_millis(100));
            }
            // No page comes: the keeper takes the DLL out some 600 ms after the last call (it is given five seconds).
            let began = Instant::now();
            while engine_loaded() && began.elapsed() < crate::testkit::slack_for(Duration::from_secs(5)) {
                std::thread::sleep(Duration::from_millis(25));
            }
            assert!(!engine_loaded(), "the DLL is still in the process 5 s after the last page");
            assert!(began.elapsed() >= Duration::from_millis(300), "the DLL went {:?} after the last call: that is no quiet time", began.elapsed());
            // `leave` is for a process that ends within the quiet time.
            assert!(pdf.draw(0, 200, 100).is_some() && engine_loaded());
            leave();
            assert!(!engine_loaded(), "`leave` left the DLL in the process");
            // And a call that comes while it is out loads it again, and is drawn.
            assert!(pdf.draw(0, 200, 100).is_some());
        }

        #[test]
        fn no_call_leaves_the_systems_drawing_in_the_process_for_the_process_to_end_in() {
            // After pages that eight threads drew at once the DLL is gone (before calls took turns it was left in 4 times in 40 runs of this with twenty pages to a thread: a net, and the
            // test above is the proof).
            let _alone = alone();
            let pdf = Arc::new(Pdf::open(Arc::new(crate::pdf_pages::samples::red_left())).expect("a file of one page opens"));
            let threads: Vec<_> = (0..8)
                .map(|_| {
                    let pdf = pdf.clone();
                    std::thread::spawn(move || (0..4).all(|_| pdf.draw(0, 200, 100).is_some()))
                })
                .collect();
            for thread in threads {
                assert!(thread.join().unwrap(), "every page is drawn");
            }
            let _turn = ENGINE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            assert!(!engine_loaded(), "Windows.Data.Pdf.dll is still in the process after the last call");
        }

        /// The steps of one call of `Pdf::draw`, in the order that it takes them, and of what the viewer does with the pixels after: the turn of the engine and the entry to the
        /// Runtime, the load of the file, the page, the options, the drawing (the wait for the system, then the BMP read back), the letting go of the objects, the leaving of the
        /// Runtime (which unloads the DLL), and the BMP that the viewer makes for its picture.
        const STEPS: [&str; 8] = ["enter", "load", "page", "options", "render", "release", "leave", "to_bmp"];

        /// The content of a page that has something to draw: rows of bars in colours, and a grid of lines.
        fn busy_page(ix: usize) -> String {
            let mut content = String::new();
            for row in 0..120 {
                let (y, width) = (40.0 + row as f32 * 5.9, 120.0 + ((row * 37 + ix * 11) % 400) as f32);
                content.push_str(&format!("{:.2} {:.2} {:.2} rg 36 {y:.1} {width:.1} 4 re f\n", (row % 7) as f32 / 7.0, (row % 5) as f32 / 5.0, ix as f32 / 12.0));
            }
            for line in 0..30 {
                content.push_str(&format!("0.5 w {} 30 m {} 760 l S\n", 40 + line * 18, 40 + line * 18));
            }
            content
        }

        fn ms(since: Instant) -> f64 {
            since.elapsed().as_secs_f64() * 1000.0
        }

        /// One call of `Pdf::draw`, taken apart: the same calls in the same order as `draw` makes them, each timed, and then the BMP that the viewer makes of the pixels.
        fn one_turn(bytes: &[u8], index: usize, px_w: u32, px_h: u32) -> [f64; 8] {
            let mut took = [0.0; 8];
            let mark = Instant::now();
            let apartment = Apartment::enter().expect("the turn of the engine is given");
            took[0] = ms(mark);
            let mark = Instant::now();
            let loaded = load(bytes).expect("the file is loaded");
            took[1] = ms(mark);
            let mark = Instant::now();
            let page = page(&loaded.document, index).expect("the page is there");
            took[2] = ms(mark);
            let mark = Instant::now();
            let options = class("Windows.Data.Pdf.PdfPageRenderOptions", None).and_then(|options| options.query(&OPTIONS)).expect("the options are made");
            took[3] = ms(mark);
            let mark = Instant::now();
            let bitmap = render(&options, &page, px_w, px_h).expect("the page is drawn");
            took[4] = ms(mark);
            let mark = Instant::now();
            // In the order that `draw` lets them go: the options, the page, the document.
            drop((options, page, loaded));
            took[5] = ms(mark);
            let mark = Instant::now();
            drop(apartment);
            took[6] = ms(mark);
            let mark = Instant::now();
            assert!(bitmap.to_bmp().is_some());
            took[7] = ms(mark);
            took
        }

        /// `count` pages drawn one after the other inside ONE entry to the Runtime, which is left once at the end: what a call would cost if the next one were already waiting for its turn and
        /// the DLL were not unloaded between them. The time of all of it, in milliseconds.
        fn one_stay(bytes: &[u8], count: usize, px_w: u32, px_h: u32) -> f64 {
            let mark = Instant::now();
            let apartment = Apartment::enter().expect("the turn of the engine is given");
            for index in 0..count {
                let loaded = load(bytes).expect("the file is loaded");
                let page = page(&loaded.document, index).expect("the page is there");
                let options = class("Windows.Data.Pdf.PdfPageRenderOptions", None).and_then(|options| options.query(&OPTIONS)).expect("the options are made");
                assert!(render(&options, &page, px_w, px_h).is_some());
            }
            drop(apartment);
            ms(mark)
        }

        /// The middle, the 90th and the largest of some times.
        fn spread(mut times: Vec<f64>) -> (f64, f64, f64) {
            times.sort_by(f64::total_cmp);
            let at = |share: f64| times[((times.len() as f64 * share).ceil() as usize).clamp(1, times.len()) - 1];
            (at(0.5), at(0.9), times[times.len() - 1])
        }

        /// What a turn of a page costs on this PC and its graphics driver (`b1925`). The viewer asks for each page near the view in the background, one call at a time, so a turn
        /// that brings two pages in is two of these calls one after the other. `CURSIO_PDF_TURNS=30 cargo test ... a_page_turn -- --nocapture --test-threads=1` makes that many turns
        /// of a Letter page at 150 and at 200 per cent in a viewer 700 points wide, and prints what each step took, so that a PC with another driver can be asked the same; with no
        /// variable it makes three of each and keeps to what must hold anywhere. It is no `#[ignore]` (the Windows lint counts those and never lets the count grow). The BMP steps are
        /// the crate's own code, so they are slower in a build that has the crate at opt-level 0, which is how the tests are built here.
        #[test]
        fn a_page_turn_is_timed_step_by_step_and_the_drawing_is_out_of_the_process_after_every_way_of_asking() {
            let _alone = alone();
            let turns = std::env::var("CURSIO_PDF_TURNS").ok().and_then(|text| text.parse::<usize>().ok()).filter(|turns| *turns > 0);
            let (runs, say) = (turns.unwrap_or(3), turns.is_some());
            let contents: Vec<String> = (0..12).map(busy_page).collect();
            let pages: Vec<(&str, &str)> = contents.iter().map(|content| ("/MediaBox [0 0 612 792]", content.as_str())).collect();
            let bytes = crate::pdf_pages::samples::pdf(&pages, "", &[]);
            let pdf = Pdf::open(Arc::new(bytes.clone())).expect("a file of twelve pages opens");
            assert_eq!(pdf.total(), 12);
            for scale in [1.5_f32, 2.0] {
                let fitted = crate::pdf_pages::fit(PageSize { width: 612.0, height: 792.0 }, 700.0, scale);
                let (px_w, px_h) = (fitted.px_w, fitted.px_h);
                let mut took: Vec<[f64; 8]> = (0..runs).map(|turn| one_turn(&bytes, turn % 12, px_w, px_h)).collect();
                // What the viewer asks for: `draw` and the BMP, in one piece, and three calls that follow each other (a turn that brings in two pages and a page that was left over).
                let asked: Vec<f64> = (0..runs).map(|turn| ms_of_page(&pdf, turn % 12, px_w, px_h)).collect();
                let apart: Vec<f64> = (0..runs.min(10)).map(|_| (0..3).map(|turn| ms_of_draw(&pdf, turn, px_w, px_h)).sum::<f64>()).collect();
                let together: Vec<f64> = (0..runs.min(10)).map(|_| one_stay(&bytes, 3, px_w, px_h)).collect();
                // The same asks with the drawing kept in the process for the burst, as it is outside the tests (b2559): the pages follow one another, so the DLL is loaded once for them.
                let (kept, apart_kept) = {
                    let _stays = Stays::for_a_while(QUIET);
                    let kept: Vec<f64> = (0..runs).map(|turn| ms_of_page(&pdf, turn % 12, px_w, px_h)).collect();
                    let apart_kept: Vec<f64> = (0..runs.min(10)).map(|_| (0..3).map(|turn| ms_of_draw(&pdf, turn, px_w, px_h)).sum::<f64>()).collect();
                    (kept, apart_kept)
                };
                assert!(took.iter().flatten().all(|step| step.is_finite() && *step >= 0.0), "every step has a time");
                if say {
                    let first = took.remove(0);
                    println!("\npdf page turn: Letter in a viewer 700 points wide at {}%: {px_w} x {px_h} pixels, {runs} turns, milliseconds", (scale * 100.0) as u32);
                    println!("  the first call of the process: {:.1} in all ({})", first.iter().sum::<f64>(), STEPS.iter().zip(first).map(|(name, took)| format!("{name} {took:.1}")).collect::<Vec<_>>().join(", "));
                    println!("  {:<8} {:>8} {:>8} {:>8}", "step", "median", "90th", "most");
                    for (ix, name) in STEPS.iter().enumerate() {
                        let (middle, ninety, most) = spread(took.iter().map(|row| row[ix]).collect());
                        println!("  {name:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}");
                    }
                    let (middle, ninety, most) = spread(took.iter().map(|row| row[..7].iter().sum::<f64>()).collect());
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (the call, without the BMP)", "call");
                    let (middle, ninety, most) = spread(asked.clone());
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (`draw` and the BMP: what a page costs the viewer)", "page");
                    let (middle, ninety, most) = spread(apart);
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (three pages, three calls that leave the Runtime each time)", "3 apart");
                    let (middle, ninety, most) = spread(together);
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (three pages in one stay, no BMP)", "3 stayed");
                    let (middle, ninety, most) = spread(kept.clone());
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (`draw` and the BMP, the drawing kept in the process for the burst: what a page costs the viewer now)", "kept");
                    let (middle, ninety, most) = spread(apart_kept.clone());
                    println!("  {:<8} {middle:>8.1} {ninety:>8.1} {most:>8.1}  (three pages, three calls, the drawing kept for the burst)", "3 kept");
                }
                assert!(kept.iter().chain(&apart_kept).all(|took| took.is_finite() && *took >= 0.0), "every ask has a time");
            }
            let _turn = ENGINE.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
            assert!(!engine_loaded(), "Windows.Data.Pdf.dll is still in the process after the last call, however the calls were made");
        }

        /// The time of a page as the viewer asks for it, `Pdf::draw` and the BMP of it, in milliseconds.
        fn ms_of_page(pdf: &Pdf, index: usize, px_w: u32, px_h: u32) -> f64 {
            let mark = Instant::now();
            assert!(pdf.draw(index, px_w, px_h).and_then(|bitmap| bitmap.to_bmp()).is_some());
            ms(mark)
        }

        /// The time of one `Pdf::draw`, in milliseconds.
        fn ms_of_draw(pdf: &Pdf, index: usize, px_w: u32, px_h: u32) -> f64 {
            let mark = Instant::now();
            assert!(pdf.draw(index, px_w, px_h).is_some());
            ms(mark)
        }
    }
}

#[cfg(test)]
mod bmp_hostile_tests;

#[cfg(test)]
mod tests {
    use super::*;

    fn sizes(of: &[(f32, f32)]) -> Vec<PageSize> {
        of.iter().map(|(width, height)| PageSize { width: *width, height: *height }).collect()
    }

    #[test]
    fn at_most_fifty_pages_are_shown_and_the_rest_is_counted() {
        assert_eq!(pages_shown(0), (0, 0));
        assert_eq!(pages_shown(12), (12, 0));
        assert_eq!(pages_shown(50), (50, 0));
        assert_eq!(pages_shown(51), (50, 1));
        assert_eq!(pages_shown(192), (50, 142));
        assert_eq!(pages_shown(usize::MAX), (50, usize::MAX - 50));
    }

    #[test]
    fn a_page_is_drawn_at_the_width_of_the_viewer_and_at_the_scale_of_the_screen() {
        let letter = PageSize { width: 612.0, height: 792.0 };
        assert_eq!(fit(letter, 612.0, 1.0), Fit { width: 612.0, height: 792.0, px_w: 612, px_h: 792 });
        assert_eq!(fit(letter, 600.0, 2.0), Fit { width: 600.0, height: 776.0, px_w: 1200, px_h: 1552 });
        assert_eq!(fit(PageSize { width: 842.0, height: 595.0 }, 500.0, 1.0), Fit { width: 500.0, height: 353.0, px_w: 500, px_h: 353 });
        // A viewer that is wider than a page can be drawn keeps it at the widest.
        assert_eq!(fit(letter, 5000.0, 1.0).width, MAX_WIDTH);
    }

    #[test]
    fn a_page_that_is_too_tall_is_drawn_narrower_and_one_with_too_many_pixels_is_drawn_with_fewer() {
        let strip = fit(PageSize { width: 100.0, height: 50_000.0 }, 600.0, 2.0);
        assert!(strip.height <= MAX_HEIGHT && strip.width < 100.0, "{strip:?}");
        assert!(strip.px_h <= MAX_EDGE && strip.px_w >= 1, "{strip:?}");
        let poster = fit(PageSize { width: 14_400.0, height: 14_400.0 }, 1200.0, 4.0);
        assert!(u64::from(poster.px_w) * u64::from(poster.px_h) <= MAX_PIXELS && poster.px_w <= MAX_EDGE && poster.px_h <= MAX_EDGE, "{poster:?}");
        assert_eq!((poster.width, poster.height), (1200.0, 1200.0), "its size on the screen does not change, only how sharp it is");
    }

    #[test]
    fn a_size_that_a_file_gives_wrongly_is_a_letter_and_a_number_that_is_not_a_number_is_no_crash() {
        for (width, height) in [(0.0, 0.0), (-5.0, 100.0), (f32::NAN, 10.0), (f32::INFINITY, 3.0), (0.5, 500.0), (1.0e9, 5.0)] {
            assert_eq!(PageSize { width, height }.sane(), PageSize { width: 612.0, height: 792.0 }, "{width} x {height}");
            let drawn = fit(PageSize { width, height }, 600.0, 2.0);
            assert!(drawn.px_w >= 1 && drawn.px_h >= 1 && drawn.width >= 1.0 && drawn.height >= 1.0, "{drawn:?}");
        }
        for (room, scale) in [(f32::NAN, 2.0), (-3.0, 2.0), (0.0, 0.0), (600.0, f32::NAN), (600.0, 1.0e9), (f32::INFINITY, f32::INFINITY)] {
            let drawn = fit(PageSize { width: 612.0, height: 792.0 }, room, scale);
            assert!(drawn.px_w >= 1 && drawn.px_w <= MAX_EDGE && drawn.px_h >= 1 && drawn.px_h <= MAX_EDGE, "{room} {scale}: {drawn:?}");
        }
    }

    #[test]
    fn the_pages_stand_one_under_the_other_with_room_between() {
        let column = Layout::of(&sizes(&[(612.0, 792.0), (612.0, 792.0), (792.0, 612.0)]), 612.0, 1.0);
        assert_eq!(column.tops, vec![16.0, 16.0 + 792.0 + 16.0, 16.0 + 2.0 * (792.0 + 16.0)]);
        assert_eq!(column.fits[2].height, 473.0, "792 x 612 at 612 wide: 612 x 612 / 792, rounded");
        assert_eq!(column.height, column.tops[2] + 473.0 + 16.0);
        assert_eq!(Layout::of(&[], 612.0, 1.0).height, 16.0);
    }

    #[test]
    fn the_pages_that_are_wanted_are_those_near_the_view() {
        let column = Layout::of(&sizes(&[(612.0, 792.0); 10]), 612.0, 1.0);
        // The first screen: page 0 is in view and page 1 begins inside a quarter of the view below it.
        assert_eq!(column.wanted(0.0, 700.0), 0..2);
        // 300 points into page 3, a view of 700: page 3, and page 4 that begins inside the view. Page 2 ended more than a quarter of a view above it.
        let top = column.tops[3] + 300.0;
        assert_eq!(column.wanted(top, 700.0), 3..5);
        // The end of the column.
        assert_eq!(column.wanted(column.height, 700.0), 9..10);
        assert_eq!(column.wanted(1.0e9, 700.0), 0..0, "a scroll that is past the end wants none");
        assert_eq!(Layout::of(&[], 612.0, 1.0).wanted(0.0, 700.0), 0..0);
    }

    #[test]
    fn the_foot_names_the_page_that_holds_the_middle_of_the_view() {
        let column = Layout::of(&sizes(&[(612.0, 792.0); 4]), 612.0, 1.0);
        assert_eq!(column.current(0.0, 700.0), 0);
        assert_eq!(column.current(column.tops[1] - 300.0, 700.0), 1, "the middle of the view is in the second page");
        assert_eq!(column.current(column.tops[1] - 400.0, 700.0), 0, "the middle is still in the first");
        assert_eq!(column.current(column.height * 2.0, 700.0), 3);
        assert_eq!(Layout::of(&[], 612.0, 1.0).current(0.0, 700.0), 0);
    }

    #[test]
    fn the_cache_lets_go_of_the_page_that_was_drawn_longest_ago_and_is_out_of_sight() {
        let seen = 2..4;
        assert_eq!(to_drop(&[0, 1, 2], &seen), Vec::<usize>::new(), "a few pages stay for the scroll that goes back");
        assert_eq!(to_drop(&[0, 1, 2, 3, 4, 5], &seen), Vec::<usize>::new());
        assert_eq!(to_drop(&[0, 1, 2, 3, 4, 5, 6], &seen), vec![0]);
        assert_eq!(to_drop(&[2, 0, 1, 3, 4, 5, 6, 7], &seen), vec![0, 1], "the wanted page 2 is the oldest and stays");
        assert_eq!(to_drop(&[2, 3, 2, 3, 2, 3, 2, 3], &seen), Vec::<usize>::new(), "none is dropped that is wanted, however many there are");
    }

    #[test]
    fn the_pixels_are_a_bmp_that_runs_from_the_top_and_whose_rows_are_padded_to_four_bytes() {
        // 3 x 2 pixels: a row of 9 bytes is padded to 12.
        let bitmap = Bitmap { width: 3, height: 2, bgrx: vec![1, 2, 3, 255, 4, 5, 6, 255, 7, 8, 9, 255, 10, 11, 12, 255, 13, 14, 15, 255, 16, 17, 18, 255] };
        let bmp = bitmap.to_bmp().unwrap();
        assert_eq!(&bmp[..2], b"BM");
        assert_eq!(u32::from_le_bytes(bmp[2..6].try_into().unwrap()) as usize, bmp.len());
        assert_eq!(bmp.len(), 54 + 12 * 2);
        assert_eq!(i32::from_le_bytes(bmp[18..22].try_into().unwrap()), 3);
        assert_eq!(i32::from_le_bytes(bmp[22..26].try_into().unwrap()), -2, "negative: the top row first");
        assert_eq!(u16::from_le_bytes(bmp[28..30].try_into().unwrap()), 24);
        assert_eq!(&bmp[54..66], &[1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0]);
        assert_eq!(&bmp[66..78], &[10, 11, 12, 13, 14, 15, 16, 17, 18, 0, 0, 0]);
        assert_eq!(Bitmap { width: 0, height: 2, bgrx: vec![] }.to_bmp(), None);
        assert_eq!(Bitmap { width: 2, height: 2, bgrx: vec![0; 15] }.to_bmp(), None, "bytes that are not the size say none");
    }

    #[test]
    fn a_file_is_named_as_a_pdf_by_its_extension_in_any_capitals() {
        use std::path::Path;
        for name in ["a.pdf", "A.PDF", "report.Pdf", "/p/dir.d/x.pDf", "two.dots.pdf"] {
            assert!(is_pdf_name(Path::new(name)), "{name}");
        }
        for name in ["pdf", "a.pdf.txt", "a.pdfx", "a.", "a", ".pdf", "dir.pdf/file", "a.p df"] {
            assert!(!is_pdf_name(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn a_pdf_begins_with_its_header_within_the_first_kilobyte() {
        assert!(has_header(b"%PDF-1.7\n"));
        assert!(has_header(b"junk in front\n%PDF-1.4\n"));
        assert!(!has_header(b"not a pdf"));
        assert!(!has_header(b""));
        assert!(!has_header(b"%PDF"));
        let mut late = vec![b' '; 2000];
        late.extend_from_slice(b"%PDF-1.4");
        assert!(!has_header(&late), "a header that begins after the first kilobyte is not one");
    }
}

/// PDF files that tests write: bytes, never a person's own file. The viewer's window tests use them too.
#[cfg(test)]
pub(crate) mod samples {
    /// A PDF written by the test: each page is `(page entries, content)`, the entries going into the page dictionary (`/MediaBox [0 0 200 100]`, and
    /// `/Rotate 90` where wanted) and the content stream being what is drawn. The cross reference table is exact, so nothing has to be repaired to
    /// read it. `extra` is added to the trailer.
    pub fn pdf(pages: &[(&str, &str)], extra: &str, objects_after: &[String]) -> Vec<u8> {
        let mut bodies: Vec<String> = Vec::new();
        let kids: Vec<String> = (0..pages.len()).map(|ix| format!("{} 0 R", 3 + 2 * ix)).collect();
        bodies.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
        bodies.push(format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()));
        for (ix, (entries, content)) in pages.iter().enumerate() {
            bodies.push(format!("<< /Type /Page /Parent 2 0 R {entries} /Contents {} 0 R /Resources << >> >>", 4 + 2 * ix));
            bodies.push(format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()));
        }
        bodies.extend(objects_after.iter().cloned());
        let mut out = b"%PDF-1.4\n".to_vec();
        let mut at = Vec::new();
        for (ix, body) in bodies.iter().enumerate() {
            at.push(out.len());
            out.extend_from_slice(format!("{} 0 obj\n{body}\nendobj\n", ix + 1).as_bytes());
        }
        let start = out.len();
        out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", bodies.len() + 1).as_bytes());
        for offset in at {
            out.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
        }
        out.extend_from_slice(format!("trailer\n<< /Size {} /Root 1 0 R {extra} >>\nstartxref\n{start}\n%%EOF\n", bodies.len() + 1).as_bytes());
        out
    }

    /// One page of 200 x 100 points whose left half (a square of 100 points) is red.
    pub fn red_left() -> Vec<u8> {
        pdf(&[("/MediaBox [0 0 200 100]", "1 0 0 rg 0 0 100 100 re f")], "", &[])
    }

    /// The stand-in for a file with a password. The file is real in its dictionary and not in its content: `/Encrypt` names the standard handler
    /// (RC4, 40 bits, revision 2), and `/O` and `/U` are the two entries that a reader checks a password with, worked out by a script (Python's
    /// `hashlib.md5` and a few lines of RC4, after algorithms 3.2 to 3.4 of the PDF 1.7 specification) for the user password `secret` and the owner
    /// password `owner`, with the identifier of 16 bytes of 0x11 and `/P -4`. The empty password, which is all that the viewer ever tries, does not
    /// open it, so CoreGraphics says the file is locked, as it does for a file that Acrobat wrote. The page's content is not encrypted: nobody reads it.
    #[cfg(any(unix, windows))]
    pub fn locked() -> Vec<u8> {
        let owner = "92fe0f4454ad4c9644693f33c07cb54f587dce1e2682fe9ecea6107a1ef630dd";
        let user = "fc2fe2dee9c946193517878449d869e9e797a1e1fc4c6b300460de286c03b489";
        let encrypt = format!("<< /Filter /Standard /V 1 /R 2 /O <{owner}> /U <{user}> /P -4 >>");
        let id = "11111111111111111111111111111111";
        pdf(&[("/MediaBox [0 0 200 100]", "1 0 0 rg 0 0 100 100 re f")], &format!("/Encrypt 5 0 R /ID [<{id}> <{id}>]"), &[encrypt])
    }
}

#[cfg(all(test, any(all(feature = "gui", target_os = "macos"), windows)))]
mod system_tests {
    use super::samples::{locked, pdf, red_left};
    use super::*;
    use std::sync::Arc;

    /// The pixel at (`x`, `y`) of a bitmap, as (red, green, blue).
    fn at(bitmap: &Bitmap, x: u32, y: u32) -> (u8, u8, u8) {
        let ix = ((y * bitmap.width + x) * 4) as usize;
        (bitmap.bgrx[ix + 2], bitmap.bgrx[ix + 1], bitmap.bgrx[ix])
    }

    fn open(bytes: Vec<u8>) -> Result<Pdf, Trouble> {
        Pdf::open(Arc::new(bytes))
    }

    #[test]
    fn a_page_of_a_pdf_that_the_test_wrote_is_drawn_on_white_paper() {
        let pdf = open(red_left()).expect("a file of one page opens");
        assert_eq!(pdf.total(), 1);
        assert_eq!(pdf.sizes(), &[PageSize { width: 200.0, height: 100.0 }]);
        let page = pdf.draw(0, 200, 100).expect("the page is drawn");
        assert_eq!((page.width, page.height, page.bgrx.len()), (200, 100, 200 * 100 * 4));
        let red = at(&page, 20, 50);
        assert!(red.0 > 240 && red.1 < 15 && red.2 < 15, "the left half is red: {red:?}");
        assert_eq!(at(&page, 150, 50), (255, 255, 255), "the right half is paper");
        assert_eq!(at(&page, 150, 5), (255, 255, 255));
        // Twice as many pixels: the same page, sharper.
        let sharp = pdf.draw(0, 400, 200).unwrap();
        let red = at(&sharp, 40, 100);
        assert!(red.0 > 240 && red.1 < 15 && red.2 < 15, "{red:?}");
        assert_eq!(at(&sharp, 300, 100), (255, 255, 255));
        assert!(page.to_bmp().is_some());
        // Fewer pixels: the same page, smaller, and filling its bitmap as well.
        let small = pdf.draw(0, 100, 50).unwrap();
        let red = at(&small, 10, 25);
        assert!(red.0 > 240 && red.1 < 15 && red.2 < 15, "{red:?}");
        assert_eq!(at(&small, 75, 25), (255, 255, 255));
        // A bitmap that is a pixel off the page's shape is filled all the same: the paper reaches the last column and the last row.
        let off = pdf.draw(0, 399, 200).unwrap();
        // Windows draws the last row and column of a page a level off white (254) where the page's edge falls between two pixels: paper all the same.
        let (corner, white) = (at(&off, 398, 199), if cfg!(windows) { 254 } else { 255 });
        assert!(corner.0 >= white && corner.1 >= white && corner.2 >= white, "the paper reaches the last column and the last row: {corner:?}");
        let red = at(&off, 198, 199);
        assert!(red.0 > 200, "the red square stands up to the bottom row: {red:?}");
    }

    #[test]
    fn a_page_that_is_turned_has_its_sides_turned_and_is_drawn_turned() {
        let pdf = open(pdf(&[("/MediaBox [0 0 200 100] /Rotate 90", "1 0 0 rg 0 0 100 100 re f")], "", &[])).unwrap();
        assert_eq!(pdf.sizes(), &[PageSize { width: 100.0, height: 200.0 }]);
        let page = pdf.draw(0, 100, 200).unwrap();
        // Turned a quarter clockwise, the left half is the upper half.
        let upper = at(&page, 50, 30);
        assert!(upper.0 > 240 && upper.1 < 15 && upper.2 < 15, "the upper half is red: {upper:?}");
        assert_eq!(at(&page, 50, 170), (255, 255, 255));
    }

    #[test]
    fn a_file_of_sixty_pages_has_sizes_for_fifty() {
        let pages: Vec<(&str, &str)> = (0..60).map(|_| ("/MediaBox [0 0 100 100]", "0 g 10 10 20 20 re f")).collect();
        let pdf = open(pdf(&pages, "", &[])).unwrap();
        assert_eq!(pdf.total(), 60);
        assert_eq!(pdf.sizes().len(), MOST_PAGES);
        assert!(pdf.draw(49, 100, 100).is_some());
        assert!(pdf.draw(50, 100, 100).is_none(), "a page past the fifty is not drawn");
    }

    #[test]
    fn a_page_is_not_drawn_past_the_bounds() {
        let pdf = open(red_left()).unwrap();
        assert!(pdf.draw(1, 200, 100).is_none(), "no second page");
        assert!(pdf.draw(0, 0, 100).is_none() && pdf.draw(0, 100, 0).is_none());
        assert!(pdf.draw(0, MAX_EDGE + 1, 10).is_none());
        assert!(pdf.draw(0, 6000, 6000).is_none(), "more pixels than MAX_PIXELS");
        // The largest page that a file may have (200 inches), drawn with what `fit` allows.
        let big = open(pdf_big()).unwrap();
        let fitted = fit(big.sizes()[0], 1200.0, 2.0);
        let drawn = big.draw(0, fitted.px_w, fitted.px_h).expect("a huge page is drawn within the bounds");
        assert!(u64::from(drawn.width) * u64::from(drawn.height) <= MAX_PIXELS);
    }

    fn pdf_big() -> Vec<u8> {
        pdf(&[("/MediaBox [0 0 14400 14400]", "0 0 1 rg 0 0 7200 7200 re f")], "", &[])
    }

    #[test]
    fn a_file_that_is_not_a_pdf_or_is_broken_is_damaged() {
        assert_eq!(open(b"not a pdf at all".to_vec()).unwrap_err(), Trouble::Damaged);
        assert_eq!(open(Vec::new()).unwrap_err(), Trouble::Damaged);
        assert_eq!(open(b"%PDF-1.4\nthe rest of this file is not a PDF\n".to_vec()).unwrap_err(), Trouble::Damaged);
        let mut cut = red_left();
        cut.truncate(40);
        assert_eq!(open(cut).unwrap_err(), Trouble::Damaged, "a file that ends in its first object has no page");
        let mut noise: Vec<u8> = b"%PDF-1.7\n".to_vec();
        noise.extend((0..4096u32).map(|n| (n.wrapping_mul(2_654_435_761) >> 24) as u8));
        assert_eq!(open(noise).unwrap_err(), Trouble::Damaged);
    }

    #[test]
    fn a_file_that_wants_a_password_is_locked_and_none_is_asked_for() {
        assert_eq!(open(locked()).unwrap_err(), Trouble::Locked);
    }

    #[test]
    fn a_page_may_be_drawn_from_another_thread_while_the_file_is_held_by_this_one() {
        let pdf = Arc::new(open(red_left()).unwrap());
        let other = pdf.clone();
        let handle = std::thread::spawn(move || other.draw(0, 200, 100).map(|page| page.bgrx.len()));
        assert!(pdf.draw(0, 100, 50).is_some());
        assert_eq!(handle.join().unwrap(), Some(200 * 100 * 4));
    }

    #[test]
    fn pages_are_drawn_by_several_threads_at_once_and_again_and_again() {
        // The viewer draws the pages near the view in the background, each on its own; what one call lets go of at its end must not be what another is using.
        let pdf = Arc::new(open(red_left()).unwrap());
        let threads: Vec<_> = (0..4)
            .map(|_| {
                let pdf = pdf.clone();
                std::thread::spawn(move || (0..3).all(|_| pdf.draw(0, 200, 100).is_some_and(|page| page.bgrx.len() == 200 * 100 * 4)))
            })
            .collect();
        for thread in threads {
            assert!(thread.join().unwrap(), "every page is drawn, on every thread, every time");
        }
    }
}
