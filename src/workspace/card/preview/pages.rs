//! A PDF in the viewer (`build57_viewer_pdf_csv`): its pages stacked in one column that scrolls, each drawn at the width of the viewer and at the
//! scale of the screen on white paper, and a foot that says where the scroll is (`Page 3 of 12`). What is decided of the pages (how big each is,
//! which are near the view, which are let go of) is `crate::pdf_pages`, which has no window in it, and so is what the system draws them with
//! (CoreGraphics on a Mac, `Windows.Data.Pdf` on Windows). Here is what the viewer does with that: the file is read and opened out of the way of the window (`read_pdf`), a page is drawn
//! when it comes near the view and not before, in the background, and kept in a small cache (`PageImages`), and the column is drawn from what is kept.
//!
//! The file is only RENDERED: no link in it is followed, no form is filled and no script runs. A file that wants a password or is damaged says so
//! in plain words with its name and shows nothing else; no password is ever asked for. A `.pdf` whose first bytes are not a PDF's is read as any
//! file is, and a quiet line says it is shown as text (`NOT_PDF`).
//!
//! A page is white paper with the quiet edge that every card has (`design::edge` of the floating tone, laid OVER the page's picture so that the
//! picture keeps its pixels: the picture viewer draws no edge of its own, and a white page on a dark card needs one to be seen as a page).
//!
//! The pictures of the pages are in the sprite atlas of the window until they are let go of (`App::drop_image`), so they are held by an entity of
//! their own, `PageImages`, which lets them go when it is released: the viewer may be put away from several places, and each of them drops it.
//!
//! The column goes by the real points of the window (what `ScrollHandle` counts in), so `Layout` is given the width of the card in real points.

use super::*;
use crate::pdf_pages::{self, Layout, Pdf, Trouble};
use gpui_kit::{Image, ImageFormat, ImageSource, RenderImage};
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Mutex;

/// What the quiet line says of a file that is named as a PDF and does not begin as one.
pub(super) const NOT_PDF: &str = tr_const!("It is not a PDF, so it is shown as text.");

/// What was made of a file that may be a PDF.
pub(super) enum Read {
    /// It is not named as one (or this build cannot draw one): it is read as any file is.
    No,
    /// It is named as one and its first bytes are not a PDF's: it is read as any file is, and the viewer says so.
    NotPdf,
    /// Read: its size and the pages, or why they are not shown.
    Done(Result<(u64, Shown), String>),
}

/// What is said when a file that is a PDF is not shown as pages: its name, and why, in plain words.
pub(super) fn trouble_words(name: &str, trouble: Trouble) -> String {
    match trouble {
        #[cfg(any(target_os = "macos", windows, test))]
        Trouble::Locked => tr_f!("{name} is protected by a password, so it is not shown.", name = name),
        Trouble::Damaged => tr_f!("{name} is damaged, so it is not shown.", name = name),
    }
}

/// A file of this computer that is named as a PDF, read (to `pdf_pages::MOST_BYTES`) and opened: out of the way of the window. The first kilobyte
/// is read first, and says whether it is a PDF at all and how big the file is, so that a file that is not one, or is too big, is not read whole.
pub(super) fn read_pdf(root: &Path, rel: &str, path: &Path) -> Read {
    if !pdf_pages::CAN_DRAW || !pdf_pages::is_pdf_name(path) {
        return Read::No;
    }
    let name = path.file_name().map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
    match crate::table_file::read_bytes(root, rel, 1024) {
        Err(why) => return Read::Done(Err(why)),
        Ok((_, head)) if !pdf_pages::has_header(&head) => return Read::NotPdf,
        Ok((size, _)) if size > pdf_pages::MOST_BYTES => {
            return Read::Done(Err(tr_f!("{name} is {size}, which is too big to show here.", name = name, size = crate::figures::size_words(size))));
        }
        Ok(_) => {}
    }
    Read::Done(crate::table_file::read_bytes(root, rel, pdf_pages::MOST_BYTES).and_then(|(size, bytes)| {
        match Pdf::open(Arc::new(bytes)) {
            Ok(pdf) => Ok((size, Shown::Pdf(Arc::new(pdf)))),
            Err(trouble) => Err(trouble_words(&name, trouble)),
        }
    }))
}

/// What the head of the card says of the file: its size and how many pages it has.
pub(super) fn details(pdf: &Pdf, size: u64) -> String {
    let total = pdf.total();
    tr_n!(total, "{size} \u{b7} {pages} page", "{size} \u{b7} {pages} pages", size = crate::figures::size_words(size), pages = diff::thousands(total))
}

/// What the foot says: which page the scroll is at, of the pages that are laid out, and in the same line the pages that are left out.
pub(super) fn foot_words(current: usize, laid_out: usize, total: usize) -> String {
    let (_, more) = pdf_pages::pages_shown(total);
    let at = tr_f!("Page {page} of {total}", page = current + 1, total = laid_out);
    if more == 0 {
        at
    } else {
        format!("{at} \u{b7} {}", tr_n!(more, "and {pages} more page", "and {pages} more pages", pages = diff::thousands(more)))
    }
}

/// A page that is drawn: its picture, and the size in pixels it was drawn at (a page whose size changed is drawn again, and the old picture is
/// what is shown, stretched, until the new one comes).
struct Drawn {
    image: Arc<RenderImage>,
    size: (u32, u32),
}

/// The drawn pages of the PDF that is open: which are kept, which are being drawn, and the task of each.
pub(super) struct PageImages {
    owner: gpui_kit::WeakEntity<Workspace>,
    pdf: Arc<Pdf>,
    drawn: HashMap<usize, Drawn>,
    /// The pages that are drawn, the one drawn longest ago first.
    order: Vec<usize>,
    /// The pages that are being drawn, and for what size: a page that is asked for at another size takes the place of the one that was (its task is dropped).
    drawing: HashMap<usize, ((u32, u32), gpui_kit::Task<()>)>,
    /// The size that each page was asked for last. A drawing that has not begun when its page is asked for at another size (the window is being
    /// pulled wider, and a frame asks for a new size at each step) finds this changed and does not take the file's turn.
    latest: Arc<Mutex<HashMap<usize, (u32, u32)>>>,
    /// The pages that could not be drawn, and at what size: they are not asked for again at it.
    failed: HashMap<usize, (u32, u32)>,
    /// The pages that are near the view now.
    wanted: Range<usize>,
}

impl PageImages {
    pub(super) fn new(pdf: Arc<Pdf>, owner: gpui_kit::WeakEntity<Workspace>, cx: &mut Context<Self>) -> PageImages {
        // The pictures are in the window's atlas until they are let go of: when the viewer is put away, wherever that is done, this entity is
        // released. The window may be in the middle of an update that took it out of the app's list (a key that puts the file away), where its atlas
        // cannot be reached, so they are let go of when that update has ended.
        cx.on_release(|this: &mut PageImages, cx| {
            let images: Vec<Arc<RenderImage>> = this.drawn.drain().map(|(_, drawn)| drawn.image).collect();
            cx.defer(move |cx| {
                for image in images {
                    cx.drop_image(image, None);
                }
            });
        })
        .detach();
        PageImages {
            owner,
            pdf,
            drawn: HashMap::new(),
            order: Vec::new(),
            drawing: HashMap::new(),
            latest: Arc::new(Mutex::new(HashMap::new())),
            failed: HashMap::new(),
            wanted: 0..0,
        }
    }

    /// The picture of page `index`, when it has one.
    fn image(&self, index: usize) -> Option<Arc<RenderImage>> {
        self.drawn.get(&index).map(|drawn| drawn.image.clone())
    }

    /// Which pages are drawn, as the harness says it: the numbers (from 0) of those that are kept, in order.
    fn kept(&self) -> Vec<usize> {
        let mut kept: Vec<usize> = self.drawn.keys().copied().collect();
        kept.sort_unstable();
        kept
    }

    /// The pages near the view are asked for: each that has no picture of the size it is laid out at, and is not being drawn at it, is drawn in the
    /// background.
    pub(super) fn want(&mut self, layout: &Layout, wanted: Range<usize>, cx: &mut Context<Self>) {
        self.wanted = wanted.clone();
        for index in wanted {
            let Some(fit) = layout.fits.get(index).copied() else { continue };
            let size = (fit.px_w, fit.px_h);
            let fresh = self.drawn.get(&index).is_some_and(|drawn| drawn.size == size);
            let underway = self.drawing.get(&index).is_some_and(|(asked, _)| *asked == size);
            if fresh || underway || self.failed.get(&index) == Some(&size) {
                continue;
            }
            if let Ok(mut latest) = self.latest.lock() {
                latest.insert(index, size);
            }
            let (pdf, renderer, latest) = (self.pdf.clone(), cx.svg_renderer(), self.latest.clone());
            let task = cx.spawn(async move |this, cx| {
                let image = cx
                    .background_executor()
                    .spawn(async move {
                        if latest.lock().ok()?.get(&index) != Some(&size) {
                            return None;
                        }
                        let bmp = pdf.draw(index, size.0, size.1)?.to_bmp()?;
                        Image::from_bytes(ImageFormat::Bmp, bmp).to_image_data(renderer).ok()
                    })
                    .await;
                let _ = this.update(cx, |this, cx| this.arrived(index, size, image, cx));
            });
            self.drawing.insert(index, (size, task));
        }
    }

    /// A page has been drawn (or could not be): it is kept, the pages that are out of sight and the longest ago are let go of when there are more than
    /// the cache holds, and the window is asked for a frame.
    fn arrived(&mut self, index: usize, size: (u32, u32), image: Option<Arc<RenderImage>>, cx: &mut Context<Self>) {
        // A page that was asked for at another size since is not this one's answer.
        if self.drawing.get(&index).map(|(asked, _)| *asked) != Some(size) {
            return;
        }
        self.drawing.remove(&index);
        match image {
            Some(image) => {
                self.failed.remove(&index);
                if let Some(old) = self.drawn.insert(index, Drawn { image, size }) {
                    cx.drop_image(old.image, None);
                }
                self.order.retain(|page| *page != index);
                self.order.push(index);
            }
            // A page that was given up because it was asked for at another size since is not a page that cannot be drawn.
            None if self.latest.lock().ok().is_some_and(|latest| latest.get(&index) != Some(&size)) => {}
            None => {
                self.failed.insert(index, size);
            }
        }
        for page in pdf_pages::to_drop(&self.order, &self.wanted) {
            self.order.retain(|kept| *kept != page);
            if let Some(old) = self.drawn.remove(&page) {
                cx.drop_image(old.image, None);
            }
        }
        let _ = self.owner.update(cx, |_, cx| cx.notify());
    }
}

/// The key that scrolls the column: the arrows by a few lines, the page keys by most of the view, Home and End to the ends. False for another key.
pub(super) fn scroll_by_key(handle: &gpui_kit::ScrollHandle, key: &str) -> bool {
    let view = f32::from(handle.bounds().size.height).max(100.0);
    let (at, most) = (f32::from(handle.offset().y), f32::from(handle.max_offset().y).max(0.0));
    let next = match key {
        "down" => at - 48.0,
        "up" => at + 48.0,
        "pagedown" | "space" => at - view * 0.9,
        "pageup" => at + view * 0.9,
        "home" => 0.0,
        "end" => -most,
        _ => return false,
    };
    handle.set_offset(gpui_kit::point(handle.offset().x, gpui_kit::px(next.clamp(-most, 0.0))));
    true
}

impl Workspace {
    /// The pages of a PDF over the card: the column that scrolls, with a page (white paper and its quiet edge) for each of the first fifty, and the foot.
    /// What is near the view is asked of `PageImages` in the same breath; a page that has no picture yet is paper.
    pub(super) fn preview_pdf(&self, preview: &Preview, pdf: &Arc<Pdf>, area: Rect, window: &Window, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        let theme = self.theme;
        let Some(images) = preview.pages.clone() else {
            return div().p(px(8.0)).child(said(tr!("Reading\u{2026}"), theme)).into_any_element();
        };
        let total = pdf.total();
        let room = (area.w * crate::scale::factor() - 2.0 * pdf_pages::GAP).max(1.0);
        let layout = Layout::of(pdf.sizes(), room, window.scale_factor());
        let handle = &preview.across;
        let measured = f32::from(handle.bounds().size.height);
        let view = if measured > 1.0 { measured } else { (area.h * crate::scale::factor() - 100.0).max(100.0) };
        let top = (-f32::from(handle.offset().y)).max(0.0);
        let (wanted, current) = (layout.wanted(top, view), layout.current(top, view));
        images.update(cx, |state, cx| state.want(&layout, wanted.clone(), cx));
        let (pictures, kept) = {
            let state = images.read(cx);
            (layout.fits.iter().enumerate().map(|(ix, _)| state.image(ix)).collect::<Vec<_>>(), state.kept())
        };
        // What the harness reads of the column: how many pages are laid out, which one the scroll is at, how big each is and which are drawn.
        let sizes: Vec<String> = layout.fits.iter().take(8).map(|fit| format!("{}x{}", fit.width, fit.height)).collect();
        *preview.pdf_said.borrow_mut() = format!(
            "preview pdf: {total} pages, {} laid out, {} more\npreview pdf at: {}\npreview pdf sizes: {}\npreview pdf drawn: {}\n",
            layout.fits.len(),
            total - layout.fits.len(),
            foot_words(current, layout.fits.len(), total),
            sizes.join(" "),
            kept.iter().map(usize::to_string).collect::<Vec<_>>().join(" ")
        );
        let edge = design::edge(&theme, Tone::Floating);
        let pages = layout.fits.iter().zip(pictures).enumerate().map(|(ix, (fit, picture))| {
            let paper = div()
                .relative()
                .w(gpui_kit::px(fit.width))
                .h(gpui_kit::px(fit.height))
                .flex_none()
                .bg(gpui_kit::white())
                .children(picture.map(|image| img(ImageSource::Render(image)).size_full().object_fit(ObjectFit::Fill)))
                // The edge is over the picture, not under it: a shadow that lies inside a box is painted under what the box holds.
                .child(div().absolute().top_0().left_0().size_full().edged(edge));
            probe::named(paper, move || format!("preview-pdf-page-{ix}"))
        });
        let column = div().w_full().flex().flex_col().items_center().gap(gpui_kit::px(pdf_pages::GAP)).py(gpui_kit::px(pdf_pages::GAP)).children(pages);
        let scroller = div().id("preview-pdf-scroll").size_full().overflow_y_scroll().track_scroll(handle).child(column);
        let foot = probe::named(
            div()
                .flex_none()
                .px(px(14.0))
                .py(px(7.0))
                .text_size(px(11.5))
                .text_color(theme.text_faint)
                .child(SharedString::from(foot_words(current, layout.fits.len(), total))),
            || "preview-pdf-foot".to_string(),
        );
        div()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(probe::named(widgets::scrolling(scroller, handle), || "preview-pdf".to_string()))
            .child(foot)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_foot_says_the_page_and_the_pages_that_are_left_out_in_one_line() {
        assert_eq!(foot_words(0, 12, 12), "Page 1 of 12");
        assert_eq!(foot_words(2, 12, 12), "Page 3 of 12");
        assert_eq!(foot_words(0, 1, 1), "Page 1 of 1");
        assert_eq!(foot_words(9, 50, 192), "Page 10 of 50 \u{b7} and 142 more pages");
        assert_eq!(foot_words(0, 50, 51), "Page 1 of 50 \u{b7} and 1 more page");
    }

    #[test]
    fn a_file_that_is_not_shown_is_told_by_its_name_in_plain_words() {
        assert_eq!(trouble_words("report.pdf", Trouble::Locked), "report.pdf is protected by a password, so it is not shown.");
        assert_eq!(trouble_words("scan.PDF", Trouble::Damaged), "scan.PDF is damaged, so it is not shown.");
    }

    /// A folder of the test's own with these files in it, taken away by the test.
    fn folder(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cursio-pages-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for (file, bytes) in files {
            std::fs::write(dir.join(file), bytes).unwrap();
        }
        dir
    }

    #[test]
    fn a_file_is_shown_as_pages_by_its_name_and_by_its_first_bytes_and_by_neither_alone() {
        let pdf = crate::pdf_pages::samples::red_left();
        let dir = folder(
            "choice",
            &[("a.pdf", &pdf), ("SCAN.PDF", &pdf), ("Mixed.Pdf", &pdf), ("words.pdf", b"Some words that are called .pdf.\n"), ("empty.pdf", b""), ("a.txt", &pdf), ("noext", &pdf)],
        );
        let read = |name: &str| read_pdf(&dir, name, &dir.join(name));
        // A name that is not a PDF's is not read here, whatever the bytes are: the file is read as any file is.
        assert!(matches!(read("a.txt"), Read::No) && matches!(read("noext"), Read::No));
        if !crate::pdf_pages::CAN_DRAW {
            assert!(matches!(read("a.pdf"), Read::No), "where nothing can draw a page, no file is offered as pages");
        } else {
            for name in ["a.pdf", "SCAN.PDF", "Mixed.Pdf"] {
                assert!(matches!(read(name), Read::Done(Ok((_, Shown::Pdf(_))))), "{name}");
            }
            // A name that is a PDF's and bytes that are not: the file is read as any file is, and the viewer says so.
            assert!(matches!(read("words.pdf"), Read::NotPdf) && matches!(read("empty.pdf"), Read::NotPdf));
            assert!(matches!(read("gone.pdf"), Read::Done(Err(why)) if why.starts_with("It cannot be read: ")));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn a_pdf_that_cannot_be_opened_or_is_too_big_is_told_by_its_name_and_a_big_one_is_not_read_whole() {
        let dir = folder(
            "trouble",
            &[("damaged.pdf", b"%PDF-1.4\nthe rest of this file is not a PDF\n"), ("locked.pdf", &crate::pdf_pages::samples::locked())],
        );
        // A file of 130 MB that begins as a PDF does: it has no bytes but a header, and a hole that the file system does not store.
        let huge = std::fs::File::create(dir.join("huge.pdf")).unwrap();
        std::io::Write::write_all(&mut &huge, b"%PDF-1.4\n").unwrap();
        huge.set_len(130 << 20).unwrap();
        let said = |name: &str| match read_pdf(&dir, name, &dir.join(name)) {
            Read::Done(Err(why)) => why,
            Read::Done(Ok(_)) => "pages".to_string(),
            Read::NotPdf => "text".to_string(),
            Read::No => "no".to_string(),
        };
        assert_eq!(said("damaged.pdf"), "damaged.pdf is damaged, so it is not shown.");
        assert_eq!(said("locked.pdf"), "locked.pdf is protected by a password, so it is not shown.");
        assert_eq!(said("huge.pdf"), "huge.pdf is 130 MB, which is too big to show here.");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
