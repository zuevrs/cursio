//! The Dock's icon, light on a light Mac and dark on a dark one. A plain `.icns` does not change with the look, so the app
//! sets its own Dock icon from the bundle's Resources: once at its start, and again each time the system's look changes
//! (`NSApplication.effectiveAppearance` is key-value observable; the windows' own look is forced by `macos::apply_appearance`
//! and does not follow the system, so it is the app's that is watched). The two files are drawn by `icon/make_icon.py` and put
//! in Resources by `bundle.sh`. Outside a bundle (`cargo run`) there is no such file and the Dock keeps what it has; and when the
//! bundle names an icon of the new form (`CFBundleIconName`, from Icon Composer) macOS 26 and later follow the look by
//! themselves, so this does nothing there; older systems do not read that form and still get the file for their look from here.
//! The row `App icon artwork` (`app_icon_art`) puts one of the two files over the look: `choose` sets the light or the dark artwork whatever the Mac is, and Automatic is all of the above. The tiles of that
//! row in Settings show the pictures of the artworks themselves (`tile_pictures`), so a person sees the shape that the Dock gets.
//! The three colourways (Ember, Moss, Slate) are PNG files in Resources: each is written once into the program's own folder, where the system reads it from,
//! and is the same on a light Mac and on a dark one. The Dock keeps such an icon only while the app runs: a tile that is pinned to the Dock shows the bundle's own icon again once the app is closed, unless the
//! chosen artwork is on the app's own file too, which `bundle.rs` does for an app that is not signed with a Developer ID (at the start, at each change of the choice, and for the new app that an update put in place).
//! A scripted run never gets here (`Shell::set_up_summoning` returns first).

mod bundle;

use crate::config::AppIconArt;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{AllocAnyThread, MainThreadMarker, define_class, msg_send};
use objc2_app_kit::{NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSApplication, NSImage};
use objc2_foundation::{NSArray, NSBundle, NSObject, NSObjectProtocol, NSString, ns_string};
use std::ffi::c_void;
use std::sync::Once;
use std::sync::atomic::{AtomicU8, Ordering};

/// The file in the bundle's Resources, without its `.icns`, that the Dock shows when the Mac is `dark`.
pub fn app_icon_for(dark: bool) -> &'static str {
    if dark { "AppIconDark" } else { "AppIcon" }
}

/// The file in Resources that the Dock shows for the artwork `art` on a Mac that is `system_dark`: Automatic is the one for the Mac's look, Light and Dark are the artwork that was asked for
/// whatever the look is. A colourway has no .icns there (`carried` is its picture); the file for the Mac's look is what stands in for it when its picture cannot be put in the Dock.
pub fn icon_file(art: AppIconArt, system_dark: bool) -> &'static str {
    match art {
        AppIconArt::Auto | AppIconArt::Ember | AppIconArt::Moss | AppIconArt::Slate => app_icon_for(system_dark),
        AppIconArt::Light => app_icon_for(false),
        AppIconArt::Dark => app_icon_for(true),
    }
}

/// Keep each picture only after its first use. A missing colourway falls back to the system artwork.
struct Picture {
    name: &'static str,
    bytes: std::sync::OnceLock<Option<Vec<u8>>>,
}

impl Picture {
    const fn new(name: &'static str) -> Self {
        Self { name, bytes: std::sync::OnceLock::new() }
    }

    fn get(&'static self) -> Option<&'static [u8]> {
        self.bytes.get_or_init(|| std::fs::read(crate::i18n::resource_path(self.name)?).ok()).as_deref()
    }
}

/// The picture of a colourway, as the PNG that `tools/make_app_icons.py` drew (512 by 512 pixels); none for the artworks drawn from .icns files.
pub fn carried(art: AppIconArt) -> Option<&'static [u8]> {
    static EMBER: Picture = Picture::new("app-icons/ember.png");
    static MOSS: Picture = Picture::new("app-icons/moss.png");
    static SLATE: Picture = Picture::new("app-icons/slate.png");
    match art {
        AppIconArt::Auto | AppIconArt::Light | AppIconArt::Dark => None,
        AppIconArt::Ember => EMBER.get(),
        AppIconArt::Moss => MOSS.get(),
        AppIconArt::Slate => SLATE.get(),
    }
}

/// The pictures of the tiles of the row `App icon artwork` in Settings: each artwork itself, 176 pixels square (four to the point of a tile of 44), cut down with `sips -Z 176` from the 1024-pixel originals of the
/// icon (`icon/AppIcon-1024.png`, `icon/AppIconDark-1024.png`) and from the 512-pixel pictures of the colourways (`carried`). They are small on purpose: the window samples a picture once for each pixel that it
/// draws, so one that is many times larger than its place comes out rough at its edges, and a tile is a small place. The Dock does not read these: it gets the two artworks of the bundle from their `.icns` files and
/// the colourways from the large pictures.
static LIGHT_TILE: Picture = Picture::new("app-icons/tiles/light.png");
static DARK_TILE: Picture = Picture::new("app-icons/tiles/dark.png");
static EMBER_TILE: Picture = Picture::new("app-icons/tiles/ember.png");
static MOSS_TILE: Picture = Picture::new("app-icons/tiles/moss.png");
static SLATE_TILE: Picture = Picture::new("app-icons/tiles/slate.png");

/// The pictures that the tile of `art` shows in the row `App icon artwork` of Settings: the artwork as the Dock gets it, so that a person who picks an icon sees the shape that comes to the Dock. One picture
/// for each artwork, and for Automatic, which follows the Mac between the two, the light one and the dark one in that order.
pub fn tile_pictures(art: AppIconArt) -> Vec<&'static [u8]> {
    let tiles: &[&'static Picture] = match art {
        AppIconArt::Auto => &[&LIGHT_TILE, &DARK_TILE],
        AppIconArt::Light => &[&LIGHT_TILE],
        AppIconArt::Dark => &[&DARK_TILE],
        AppIconArt::Ember => &[&EMBER_TILE],
        AppIconArt::Moss => &[&MOSS_TILE],
        AppIconArt::Slate => &[&SLATE_TILE],
    };
    tiles.iter().filter_map(|tile| tile.get()).collect()
}

/// The artwork that `app_icon_art` says, as the number it is kept by: 0 Automatic, 1 Light, 2 Dark, 3 Ember, 4 Moss, 5 Slate.
static ART: AtomicU8 = AtomicU8::new(0);

fn art_code(art: AppIconArt) -> u8 {
    match art {
        AppIconArt::Auto => 0,
        AppIconArt::Light => 1,
        AppIconArt::Dark => 2,
        AppIconArt::Ember => 3,
        AppIconArt::Moss => 4,
        AppIconArt::Slate => 5,
    }
}

fn art_of(code: u8) -> AppIconArt {
    match code {
        1 => AppIconArt::Light,
        2 => AppIconArt::Dark,
        3 => AppIconArt::Ember,
        4 => AppIconArt::Moss,
        5 => AppIconArt::Slate,
        _ => AppIconArt::Auto,
    }
}

fn art_chosen() -> AppIconArt {
    art_of(ART.load(Ordering::Relaxed))
}

/// The file the system reads the picture of a colourway from: the program writes it into its own folder the first time, and again when the file is not the picture that this build carries
/// (an update that redraws the icons). `None` when the folder cannot be written, and then the Dock keeps what it has.
fn carried_file(art: AppIconArt, bytes: &[u8]) -> Option<std::path::PathBuf> {
    let path = crate::config::data_dir().join("app-icons").join(format!("{}.png", art.word()));
    if std::fs::read(&path).ok().as_deref() != Some(bytes) {
        std::fs::create_dir_all(path.parent()?).ok()?;
        crate::atomic_file::write(&path, bytes, crate::atomic_file::Mode::Usual).ok()?;
    }
    Some(path)
}

/// The system's major version (26 for macOS 26.5) from the kernel's product version, or `None` when it cannot be read.
fn system_major() -> Option<u32> {
    let mut text = [0u8; 32];
    let mut size = text.len();
    // SAFETY: `kern.osproductversion` writes a NUL-terminated string of at most `size` bytes into `text`, and `size` is its length.
    let failed = unsafe {
        libc::sysctlbyname(c"kern.osproductversion".as_ptr(), text.as_mut_ptr().cast::<libc::c_void>(), &mut size, std::ptr::null_mut(), 0)
    } != 0;
    if failed {
        return None;
    }
    major_of(std::str::from_utf8(&text[..size]).ok()?.trim_end_matches('\0'))
}

/// The number before the first dot: "26.5" gives 26 and "15.6.1" gives 15.
fn major_of(version: &str) -> Option<u32> {
    version.split('.').next()?.parse().ok()
}

/// Whether the system draws an icon of the new form in the Mac's look by itself: macOS 26 and later read the `CFBundleIconName`
/// and the `Assets.car` it names, older ones show the plain file whatever the look. A version that is not known counts as an old
/// one, which only costs the file that the app sets itself.
fn draws_new_icon_itself(major: Option<u32>) -> bool {
    major.is_some_and(|major| major >= 26)
}

/// Puts the Dock's icon right for the artwork that is chosen and the look the Mac has now. Nothing is done when the file is not there.
fn set_icon(mtm: MainThreadMarker) {
    let app = NSApplication::sharedApplication(mtm);
    // A colourway is the same picture on a light Mac and on a dark one, so the look is not asked; when its picture cannot be put in the Dock what follows gives the Mac's own.
    let art = art_chosen();
    if let Some(bytes) = carried(art) {
        let image = carried_file(art, bytes).and_then(|path| {
            let path = NSString::from_str(path.to_str()?);
            NSImage::initWithContentsOfFile(NSImage::alloc(), &path)
        });
        if let Some(image) = image {
            // SAFETY: a live image, set from the main thread.
            unsafe { app.setApplicationIconImage(Some(&image)) };
            return;
        }
    }
    // SAFETY: the two names are the system's own statics. `bestMatch` is how a look is told from the others (high contrast
    // and the vibrant looks included), and the list holds the two that Cursio has an icon for.
    let dark = unsafe {
        let looks = NSArray::from_slice(&[NSAppearanceNameAqua, NSAppearanceNameDarkAqua]);
        let best = app.effectiveAppearance().bestMatchFromAppearancesWithNames(&looks);
        best.is_some_and(|name| name.isEqualToString(NSAppearanceNameDarkAqua))
    };
    let name = NSString::from_str(icon_file(art, dark));
    let Some(path) = NSBundle::mainBundle().pathForResource_ofType(Some(&name), Some(ns_string!("icns"))) else {
        return;
    };
    if let Some(image) = NSImage::initWithContentsOfFile(NSImage::alloc(), &path) {
        // SAFETY: a live image, set from the main thread.
        unsafe { app.setApplicationIconImage(Some(&image)) };
    }
}

define_class!(
    // SAFETY: `NSObject` has no subclassing requirements and `Watcher` does not implement `Drop`.
    #[unsafe(super(NSObject))]
    struct Watcher;

    unsafe impl NSObjectProtocol for Watcher {}

    impl Watcher {
        /// The system's look changed.
        #[unsafe(method(observeValueForKeyPath:ofObject:change:context:))]
        fn look_changed(&self, _key: Option<&NSString>, _of: Option<&AnyObject>, _change: Option<&AnyObject>, _context: *mut c_void) {
            if let Some(mtm) = MainThreadMarker::new() {
                set_icon(mtm);
            }
        }
    }
);

/// Whether the system draws the app's icon itself in the Mac's look: the bundle names an icon of the new form and the system is one that reads it.
fn system_draws_the_icon() -> bool {
    NSBundle::mainBundle().objectForInfoDictionaryKey(ns_string!("CFBundleIconName")).is_some() && draws_new_icon_itself(system_major())
}

/// Whether the artwork that is chosen also stays on the app's own file, so that Finder, Launchpad and a tile that is pinned to the Dock show it and not only the Dock tile of the running app. It is so for an app
/// that is not signed with a Developer ID and whose folder can be written (`bundle.rs`); the line under the row in Settings says which. Until the start has looked at the signature it is false.
pub fn on_the_bundle() -> bool {
    bundle::reaches()
}

/// Puts the artwork that `app_icon_art` says in the Dock now, and keeps it there while the app runs (`set_icon` reads it whenever the look changes). Light, Dark and the colourways are set as the
/// Dock's image, over what the system draws by itself; Automatic gives the bundle's own icon back where the system draws it, and the file for the Mac's look where it does not. Nothing is done
/// to the Dock when the choice is the one that is in it already. The app's own file is looked at on every call, as that is what a start, a change of the choice and an update need (`bundle::keep`
/// does nothing where nothing has changed).
pub fn choose(art: AppIconArt) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    bundle::keep(art);
    if ART.swap(art_code(art), Ordering::Relaxed) == art_code(art) {
        return;
    }
    if art == AppIconArt::Auto && system_draws_the_icon() {
        // SAFETY: no image gives the app's own icon back; it is set from the main thread.
        unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(None) };
    } else {
        set_icon(mtm);
    }
}

/// Sets the Dock's icon now, and again whenever the Mac changes its look. Once: a second window does not watch again.
pub fn follow_appearance() {
    static ONCE: Once = Once::new();
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    ONCE.call_once(|| {
        if system_draws_the_icon() {
            return;
        }
        set_icon(mtm);
        let this = Watcher::alloc().set_ivars(());
        // SAFETY: `NSObject`'s `init` is its designated initializer.
        let watcher: Retained<Watcher> = unsafe { msg_send![super(this), init] };
        let app = NSApplication::sharedApplication(mtm);
        // SAFETY: key-value observing does not retain its observer, so the watcher is kept for as long as the app runs (it is
        // leaked on purpose); no option is asked for, as the look is read again when told; the context is not used.
        unsafe {
            let _: () = msg_send![&*app, addObserver: &*watcher, forKeyPath: ns_string!("effectiveAppearance"), options: 0usize, context: std::ptr::null_mut::<c_void>()];
        }
        std::mem::forget(watcher);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The three places that must agree on the names: this module, the files `icon/make_icon.py` draws and the lines of
    /// `bundle.sh` that put them in Resources (and the line of `icon/put_icon.sh`, which `bundle.sh` runs, that names the compiled icon).
    #[test]
    fn a_dark_mac_gets_the_dark_icon_and_both_files_are_made_and_bundled_under_those_names() {
        assert_eq!(app_icon_for(false), "AppIcon");
        assert_eq!(app_icon_for(true), "AppIconDark");
        let root = crate::testkit::tree::root().to_str().expect("the tree is at a path that is text");
        let bundle = std::fs::read_to_string(format!("{root}/bundle.sh")).expect("bundle.sh");
        let put_icon = std::fs::read_to_string(format!("{root}/icon/put_icon.sh")).expect("icon/put_icon.sh");
        for dark in [false, true] {
            let name = app_icon_for(dark);
            assert!(std::path::Path::new(&format!("{root}/icon/{name}.icns")).is_file(), "icon/{name}.icns is drawn");
            assert!(bundle.contains(&format!("Resources/{name}.icns")), "bundle.sh puts {name}.icns in Resources");
        }
        let package = std::path::Path::new(&format!("{root}/icon/{}.icon/icon.json", app_icon_for(false))).is_file();
        assert!(package, "icon/{}.icon is the package that actool compiles", app_icon_for(false));
        assert!(
            put_icon.contains(&format!("<key>CFBundleIconName</key><string>{}</string>", app_icon_for(false))),
            "icon/put_icon.sh names the compiled icon as the package and the plain file are named"
        );
    }

    /// The artwork that the file asks for is the one that is set: Automatic is the Mac's look, and Light and Dark are their own file on a light Mac and on a dark one.
    #[test]
    fn automatic_follows_the_look_and_light_and_dark_are_their_artwork_whatever_the_look_is() {
        for dark in [false, true] {
            assert_eq!(icon_file(AppIconArt::Auto, dark), app_icon_for(dark), "Automatic is the file of the Mac's look");
            assert_eq!(icon_file(AppIconArt::Light, dark), app_icon_for(false), "Light is the light artwork, the Mac dark or not: {dark}");
            assert_eq!(icon_file(AppIconArt::Dark, dark), app_icon_for(true), "Dark is the dark artwork, the Mac dark or not: {dark}");
        }
        let files: std::collections::BTreeSet<&str> = AppIconArt::ALL.iter().flat_map(|art| [false, true].map(|dark| icon_file(*art, dark))).collect();
        assert_eq!(files.len(), 2, "the two artworks that Cursio has in the bundle, and no third file (a colourway is a picture it carries): {files:?}");
    }

    /// A colourway is a picture that the program carries and the Dock gets whatever the Mac's look is; the three artworks that are files of the bundle carry nothing. The picture is the PNG that
    /// the script drew, 512 pixels square in 8 bits of red, green, blue and alpha, and no two colourways have the same one.
    #[test]
    fn a_colourway_is_a_picture_the_program_carries_and_the_others_are_files_of_the_bundle() {
        let mut seen = std::collections::BTreeSet::new();
        for art in AppIconArt::ALL {
            let picture = carried(art);
            assert_eq!(picture.is_some(), art.plate().is_some(), "{art:?}: a colourway carries its picture, the artworks of the bundle do not");
            let Some(bytes) = picture else { continue };
            assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n", "{art:?} is a PNG");
            let be = |at: usize| u32::from_be_bytes(bytes[at..at + 4].try_into().expect("four bytes"));
            assert_eq!((be(16), be(20), bytes[24], bytes[25]), (512, 512, 8, 6), "{art:?}: width, height, depth and colour type of its header");
            assert!(seen.insert(bytes), "{art:?}: its picture is its own");
        }
        assert_eq!(seen.len(), 3);
    }

    /// The tile of every artwork in the row `App icon artwork` is a picture of that artwork and never a drawing of it by blocks (the row once drew a ball with two eyes for all six): each has a picture, each
    /// picture is a PNG that decodes and is at least 88 pixels (a tile of 44 points on a screen of two pixels to the point), Automatic has the two that it follows, and no two tiles show the same picture.
    #[test]
    fn every_artwork_has_a_picture_for_its_tile_that_decodes() {
        let mut alone = std::collections::BTreeSet::new();
        for art in AppIconArt::ALL {
            let pictures = tile_pictures(art);
            assert_eq!(pictures.len(), if art == AppIconArt::Auto { 2 } else { 1 }, "{art:?}: one picture for a tile, and the light one and the dark one for Automatic");
            for bytes in &pictures {
                let decoded = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).unwrap_or_else(|why| panic!("{art:?}: its picture does not decode as a PNG: {why}"));
                assert!(decoded.width() >= 88 && decoded.height() >= 88, "{art:?}: its picture is {} by {} pixels, under 88", decoded.width(), decoded.height());
            }
            if art != AppIconArt::Auto {
                assert!(alone.insert(pictures[0]), "{art:?}: its tile shows the picture of another artwork");
            }
        }
        assert_eq!(alone.len(), 5);
        // A comparison and not `assert_eq!`: a failure of that would print both pictures as numbers.
        assert!(tile_pictures(AppIconArt::Auto) == [tile_pictures(AppIconArt::Light)[0], tile_pictures(AppIconArt::Dark)[0]], "Automatic is the light tile and the dark tile");
    }

    /// The number that an artwork is kept by is read back as the same artwork, and one that is no artwork's is Automatic.
    #[test]
    fn each_artwork_is_read_back_from_the_number_it_is_kept_by() {
        let codes: std::collections::BTreeSet<u8> = AppIconArt::ALL.iter().map(|art| art_code(*art)).collect();
        assert_eq!(codes.len(), AppIconArt::ALL.len(), "no two artworks share a number");
        for art in AppIconArt::ALL {
            assert_eq!(art_of(art_code(art)), art, "{art:?}");
        }
        assert_eq!(art_of(200), AppIconArt::Auto);
    }

    /// The new form of the icon is the system's to draw on macOS 26 and later only: an older system has to be given the file for
    /// the look it is in, so the app does not step aside there.
    #[test]
    fn only_macos_26_and_later_draws_the_new_icon_itself() {
        assert_eq!(major_of("26.5"), Some(26));
        assert_eq!(major_of("15.6.1"), Some(15));
        assert_eq!(major_of(""), None);
        assert_eq!(major_of("beta"), None);
        assert!(draws_new_icon_itself(Some(26)) && draws_new_icon_itself(Some(27)));
        assert!(!draws_new_icon_itself(Some(15)) && !draws_new_icon_itself(Some(13)) && !draws_new_icon_itself(None));
    }

    /// The Mac that runs the test says its own version (a failed read would silently count as an old system).
    #[test]
    fn the_system_says_its_major_version() {
        assert!(system_major().is_some_and(|major| major >= 11), "{:?}", system_major());
    }
}
