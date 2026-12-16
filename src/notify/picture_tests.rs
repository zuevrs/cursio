//! The picture on a banner (b3508): what the tile of an agent is made into, and the request that the system is handed. These build everything but the post itself: the file is written, the request is read back, and
//! nothing is ever posted to the system. What the system does with the request (that the picture shows on the banner and the buttons stay) is seen only in a real window.

use super::picture::*;
use super::{Kind, Poster};
use crate::mark::Status;
use crate::theme::{Appearance, Theme};
use crate::vendors::VendorId;
use crate::widgets::{self, Face, Place, Tint};
use gpui_kit::{SystemNotification, SystemNotificationAction};
use std::time::{Duration, SystemTime};

fn renderer() -> gpui_kit::SvgRenderer {
    gpui_kit::SvgRenderer::new(std::sync::Arc::new(()))
}

/// The tile that the rail gives an agent of this vendor: its logo in the colour of its card.
fn look_of(vendor: VendorId, theme: Theme) -> Look {
    let spec = vendor.spec();
    Look { face: Face::Logo(spec.logo), tint: Tint { rgb: crate::mark::auto_rgb(spec.key), chosen: false }, theme }
}

/// The picture of `look` with `dot`, as it is when the system reads it.
fn picture_of(look: &Look, dot: Option<Status>) -> image::RgbaImage {
    let svg = tile_svg(look, dot).expect("a tile is drawn for a logo");
    let png = png_of(&svg, &renderer()).expect("the tile is drawn");
    image::load_from_memory_with_format(&png, image::ImageFormat::Png).expect("a PNG").to_rgba8()
}

/// A colour as the three bytes that a picture holds.
fn bytes_of(colour: gpui_kit::Hsla) -> [u8; 3] {
    let rgb = colour.to_rgb();
    [rgb.r, rgb.g, rgb.b].map(|part| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}

fn near(pixel: &image::Rgba<u8>, want: [u8; 3]) -> bool {
    pixel[3] == 255 && (0..3).all(|at| pixel[at].abs_diff(want[at]) <= 3)
}

/// How many pixels of the picture are of this colour.
fn count(picture: &image::RgbaImage, want: [u8; 3]) -> usize {
    picture.pixels().filter(|pixel| near(pixel, want)).count()
}

/// The plate that the rail would paint under this look's logo.
fn plate_of(look: &Look) -> [u8; 3] {
    bytes_of(widgets::card_painted(Place::square(128.0), look.tint, &look.face, true, look.theme).plate)
}

fn notification(tag: &str) -> SystemNotification {
    SystemNotification {
        tag: tag.to_string().into(),
        title: "Claude \u{b7} api".to_string().into(),
        body: "Needs your answer".to_string().into(),
        actions: vec![
            SystemNotificationAction { id: "open".to_string().into(), label: "Open".to_string().into() },
            SystemNotificationAction { id: "allow".to_string().into(), label: "Allow".to_string().into() },
        ],
    }
}

#[test]
fn the_tile_of_every_agent_is_a_picture_of_the_side_the_system_is_given_with_its_logo_on_the_plate_that_the_rail_paints() {
    for theme in [Theme::new(Appearance::Dark), Theme::new(Appearance::Light)] {
        for vendor in VendorId::ALL {
            let look = look_of(vendor, theme);
            let picture = picture_of(&look, None);
            assert_eq!((picture.width(), picture.height()), (SIDE, SIDE), "{vendor:?}");
            let plate = plate_of(&look);
            assert!(near(picture.get_pixel(2, 2), plate), "{vendor:?}: the plate is the rail's and it fills the picture to its corners");
            let logo = picture.pixels().filter(|pixel| !near(pixel, plate)).count();
            assert!(logo > 600, "{vendor:?}: the logo is drawn on the plate, and {logo} pixels are not the plate's");
        }
    }
}

#[test]
fn a_colour_that_a_person_chose_for_the_pane_is_the_plate_of_its_picture_as_it_is_the_plate_of_its_tile() {
    let theme = Theme::new(Appearance::Dark);
    let mut look = look_of(VendorId::Codex, theme);
    look.tint = Tint { rgb: 0x2f8f5b, chosen: true };
    let picture = picture_of(&look, None);
    assert!(near(picture.get_pixel(2, 2), plate_of(&look)));
    assert_ne!(plate_of(&look), plate_of(&look_of(VendorId::Codex, theme)), "a chosen colour is another plate than the agent's own");
}

#[test]
fn the_dot_of_a_picture_is_the_colour_of_how_the_agent_stands_and_a_picture_that_says_nothing_has_none() {
    let theme = Theme::new(Appearance::Dark);
    let look = look_of(VendorId::Claude, theme);
    let bare = picture_of(&look, None);
    for status in [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working] {
        let want = bytes_of(dot_colour(status, theme, widgets::card_painted(Place::square(128.0), look.tint, &look.face, true, theme).plate));
        // The tile itself may have pixels near the colour of a state (48 pixels of the bare picture of the Claude tile are within three parts of Working's), so what the dot is is
        // what the picture has MORE of that colour with it than without it, and the picture that says nothing is the one that lacks them.
        let (with, without) = (count(&picture_of(&look, Some(status)), want), count(&bare, want));
        assert!(with >= without + 150, "{status:?} is a dot of its own colour: {with} pixels of it with the dot, {without} in the picture with no dot");
    }
}

#[test]
fn a_state_whose_colour_is_not_solid_is_a_solid_dot_as_it_reads_on_the_plate() {
    let mut theme = Theme::new(Appearance::Dark);
    theme.waiting = gpui_kit::Hsla { h: 0.0, s: 0.0, l: 1.0, a: 0.5 };
    let black = gpui_kit::Hsla { h: 0.0, s: 0.0, l: 0.0, a: 1.0 };
    let dot = dot_colour(Status::Needs, theme, black);
    assert_eq!(dot.to_rgb().a, 1.0, "no opacity is left to show the plate through");
    assert!(bytes_of(dot).iter().all(|part| part.abs_diff(128) <= 1), "half of white over black is the middle grey: {:?}", bytes_of(dot));
    for status in [Status::Needs, Status::Failed, Status::Limit, Status::Unseen, Status::Working] {
        assert_eq!(dot_colour(status, Theme::new(Appearance::Light), black).to_rgb().a, 1.0, "{status:?} is solid on any plate");
    }
}

#[test]
fn every_kind_of_banner_says_how_the_agent_stands_or_says_nothing_of_it() {
    assert_eq!(dot_of(Kind::Waiting), Some(Status::Needs));
    assert_eq!(dot_of(Kind::Failed), Some(Status::Failed));
    assert_eq!(dot_of(Kind::Finished), Some(Status::Unseen));
    assert_eq!(dot_of(Kind::Reset), Some(Status::Limit));
    assert_eq!(dot_of(Kind::Working), Some(Status::Working));
    for kind in [Kind::Bell, Kind::Message, Kind::Told] {
        assert_eq!(dot_of(kind), None, "{kind:?} says nothing of an agent");
    }
    // A kind that gets a dot is one that a state of the grid is named for, or the limit's reset: the dots of the picture follow the grid.
    for kind in [Kind::Waiting, Kind::Failed, Kind::Finished, Kind::Working] {
        assert!(kind.grid_state().is_some() && dot_of(kind).is_some(), "{kind:?}");
    }
}

#[test]
fn a_face_that_is_no_logo_has_no_picture() {
    let theme = Theme::new(Appearance::Dark);
    for face in [Face::Initials("AB".to_string()), Face::Glyph(crate::assets::PROMPT)] {
        let look = Look { face: face.clone(), tint: Tint::from(0x336699), theme };
        assert_eq!(tile_svg(&look, Some(Status::Needs)), None, "{face:?}");
    }
    let missing = Look { face: Face::Logo("cursio/logo-nobody-has.svg"), tint: Tint::from(0x336699), theme };
    assert_eq!(tile_svg(&missing, None), None, "a logo that the window has no file for");
}

#[test]
fn a_logo_file_that_is_not_what_it_should_be_gives_no_tile_and_never_a_panic() {
    let broken = [
        "",
        "<svg",
        "<svg viewBox=\"0 0 24 24\"/>",
        "<svg viewBox=\"0 0 0 0\"></svg>",
        "<svg viewBox=\"0 0 24\"></svg>",
        "<svg viewBox=\"a b c d\"></svg>",
        "<svg viewBox=\"0 0 inf inf\"></svg>",
        "<svg viewBox=\"0 0 NaN 24\"></svg>",
        "</svg><svg viewBox=\"0 0 1 1\">",
        "<svg viewBox=\"0 0 24 24\">",
        "<svg></svg>",
    ];
    for svg in broken {
        assert!(parts_of(svg).is_none(), "{svg:?}");
    }
    let odd = parts_of("\u{1f4a5}<svg viewBox=\"0,0, 24 ,24\" fill-rule=\"evenodd\">\u{1f4a5}</svg>\u{1f4a5}").expect("commas and a spare space are read");
    assert_eq!((odd.view, odd.rule, odd.inner), ([0.0, 0.0, 24.0, 24.0], Some("evenodd"), "\u{1f4a5}"));
}

#[test]
fn a_picture_is_written_for_the_system_to_take_and_the_request_has_the_banners_words_buttons_and_name() {
    let dir = crate::testkit::scratch::fresh("banner-picture").join("pictures");
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    let told = notification("cursio:ask-5");
    let request = request_in(&dir, &told, &look, Some(Status::Needs), &renderer()).expect("a request is made");
    assert_eq!(request.identifier, "cursio:ask-5", "the name of the banner, so that a newer one replaces it and a press brings its name back");
    // Mended to the new fact: the first line `Claude \u{b7} api` ends in a tab as the first line of every banner about a pane does, so it is split into a title and a subtitle here too.
    assert_eq!((request.title.as_str(), request.subtitle.as_deref(), request.body.as_str()), ("Claude", Some("api"), "Needs your answer"));
    assert_eq!(request.buttons, [("open".to_string(), "Open".to_string()), ("allow".to_string(), "Allow".to_string())], "the buttons in order, each with its name");
    assert_eq!(request.attachment.identifier, "cursio:ask-5");
    assert_eq!(request.attachment.type_hint, "public.png");
    assert_eq!(request.attachment.path.parent(), Some(dir.as_path()), "the file is in the folder it was asked for");
    assert_eq!(request.attachment.path.extension().and_then(|extension| extension.to_str()), Some("png"));
    let bytes = std::fs::read(&request.attachment.path).expect("the file is there for the system to read");
    assert!(bytes.starts_with(&[0x89, b'P', b'N', b'G']), "it is a PNG");
    let made = image::load_from_memory(&bytes).expect("a picture");
    assert_eq!((made.width(), made.height()), (SIDE, SIDE));
}

#[test]
fn the_first_line_of_a_banner_about_a_pane_shows_the_project_as_the_title_and_the_tab_under_it_whatever_the_banner_says_of_the_agent() {
    // Mended to the new fact: the first line of every banner about a pane is `project \u{b7} tab`, so the split is made for a banner that says how an agent stands as well; before, such a banner
    // kept its one line, because its title was the agent and the tab. The dot says how the agent stands and is no part of the words.
    let dir = crate::testkit::scratch::fresh("banner-picture-subtitle").join("pictures");
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    let mut told = notification("cursio::7#12");
    told.title = "api \u{b7} fix login".to_string().into();
    let second_line = |told: &SystemNotification, dot: Option<Status>| {
        let request = request_in(&dir, told, &look, dot, &renderer()).expect("a request");
        (request.title, request.subtitle)
    };
    let split = ("api".to_string(), Some("fix login".to_string()));
    assert_eq!(second_line(&told, None), split);
    assert_eq!(second_line(&told, Some(Status::Needs)), split);
    // A computer that stands between them belongs to the project's side, and the tab is always the last.
    told.title = "api \u{b7} devbox \u{b7} fix login".to_string().into();
    assert_eq!(second_line(&told, None), ("api \u{b7} devbox".to_string(), Some("fix login".to_string())));
    // A title with no middle dot has no second line.
    told.title = "api".to_string().into();
    assert_eq!(second_line(&told, None), ("api".to_string(), None));
}

#[test]
fn the_banners_of_one_pane_share_a_thread_and_another_pane_has_its_own() {
    let dir = crate::testkit::scratch::fresh("banner-picture-thread").join("pictures");
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    let thread = |name: &str| request_in(&dir, &notification(name), &look, Some(Status::Needs), &renderer()).expect("a request").thread;
    assert_eq!(thread("cursio::7#12"), Some("cursio::7".to_string()), "the pane's own tag, without the number that makes a banner's name its own");
    assert_eq!(thread("cursio::7#13"), thread("cursio::7#12"), "a newer banner of the pane is in the same stack");
    assert_ne!(thread("cursio::8#14"), thread("cursio::7#12"), "another pane is another stack");
    assert_eq!(thread("cursio:devbox:7#15"), Some("cursio:devbox:7".to_string()), "a pane of another computer is not the pane of the same number here");
    assert_eq!(thread("cursio:ask-5"), None, "a name that is no pane's is in no stack");
}

#[test]
fn a_banner_without_buttons_has_a_request_without_buttons_and_two_banners_never_share_a_file() {
    let dir = crate::testkit::scratch::fresh("banner-picture-two").join("pictures");
    let look = look_of(VendorId::Codex, Theme::new(Appearance::Light));
    let mut plain = notification("cursio:3");
    plain.actions.clear();
    let first = request_in(&dir, &plain, &look, None, &renderer()).expect("a request");
    let second = request_in(&dir, &plain, &look, None, &renderer()).expect("a request");
    assert!(first.buttons.is_empty());
    assert_ne!(first.attachment.path, second.attachment.path, "the system takes a file away when it takes the attachment, so each banner has its own");
    assert!(first.attachment.path.exists() && second.attachment.path.exists());
}

#[test]
fn a_face_that_is_no_logo_makes_no_request_and_writes_nothing() {
    let dir = crate::testkit::scratch::fresh("banner-picture-none");
    let look = Look { face: Face::Initials("AB".to_string()), tint: Tint::from(0x336699), theme: Theme::new(Appearance::Dark) };
    assert_eq!(request_in(&dir, &notification("cursio:1"), &look, Some(Status::Needs), &renderer()), None);
    assert_eq!(std::fs::read_dir(&dir).map(|entries| entries.count()).unwrap_or(0), 0);
}

#[cfg(unix)]
#[test]
fn a_folder_that_someone_else_could_have_made_is_never_written_in_and_one_of_the_persons_own_is_made_shut_to_the_others() {
    use std::os::unix::fs::PermissionsExt as _;
    let mode_of = |path: &std::path::Path| std::fs::symlink_metadata(path).unwrap().permissions().mode() & 0o777;
    let root = crate::testkit::scratch::fresh("banner-picture-private");
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    let told = notification("cursio:4");
    // The temporary folder is `/tmp` where `TMPDIR` says so, and a folder that the others can enter may be one that one of them made first.
    for (name, mode) in [("group", 0o770), ("others-read", 0o755), ("others-write", 0o777)] {
        let open = root.join(name);
        std::fs::create_dir(&open).unwrap();
        std::fs::set_permissions(&open, std::fs::Permissions::from_mode(mode)).unwrap();
        assert_eq!(request_in(&open, &told, &look, Some(Status::Needs), &renderer()), None, "{name}");
        assert_eq!(std::fs::read_dir(&open).unwrap().count(), 0, "{name}: nothing is written in it");
    }
    // A link under the name is a place that someone chose, though it leads to a folder of the person's own.
    let target = root.join("target");
    std::fs::create_dir(&target).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(0o700)).unwrap();
    crate::os_fs::symlink(&target, root.join("linked")).unwrap();
    assert_eq!(request_in(&root.join("linked"), &told, &look, Some(Status::Needs), &renderer()), None);
    assert_eq!(std::fs::read_dir(&target).unwrap().count(), 0, "nothing is put where the link leads");
    // The folder that is not there is made for the person alone, and what is written in it is the person's alone.
    let own = root.join("own");
    let request = request_in(&own, &told, &look, Some(Status::Needs), &renderer()).expect("the person's own folder is written in");
    assert_eq!(mode_of(&own), 0o700);
    assert_eq!(mode_of(&request.attachment.path), 0o600);
    assert!(request_in(&own, &told, &look, Some(Status::Needs), &renderer()).is_some(), "and again, now that it is there");
}

#[test]
fn an_old_picture_that_the_system_did_not_take_is_swept_away_and_nothing_else_is() {
    let dir = crate::testkit::scratch::fresh("banner-picture-sweep");
    let now = SystemTime::now();
    let aged = |name: &str, age: Duration| {
        let path = dir.join(name);
        std::fs::write(&path, b"x").expect("a file");
        std::fs::File::options().write(true).open(&path).and_then(|file| file.set_modified(now - age)).expect("an age");
        path
    };
    let old = aged("banner-12-0.png", Duration::from_secs(7200));
    let fresh = aged("banner-12-1.png", Duration::from_secs(60));
    let theirs = aged("notes.png", Duration::from_secs(7200));
    let other = aged("banner-12-2.txt", Duration::from_secs(7200));
    sweep(&dir, now, Duration::from_secs(3600));
    assert!(!old.exists(), "a picture of ours that is old goes");
    assert!(fresh.exists(), "one that is new stays: the system may be about to take it");
    assert!(theirs.exists() && other.exists(), "a file that is not one of ours is never touched");
    sweep(&dir.join("not-there"), now, Duration::from_secs(1));
}

#[test]
fn the_buttons_of_a_banner_are_one_category_for_one_set_of_them() {
    let open = [("open".to_string(), "Open".to_string())];
    let both = [("open".to_string(), "Open".to_string()), ("allow".to_string(), "Allow".to_string())];
    assert_eq!(category_name(&open), category_name(&open.clone()), "the same buttons are the same category, so that banners share it");
    assert_ne!(category_name(&open), category_name(&both));
    assert_ne!(category_name(&open), category_name(&[("open".to_string(), "Open it".to_string())]), "a button with another word is another one");
    assert_ne!(category_name(&[("ab".to_string(), "c".to_string())]), category_name(&[("a".to_string(), "bc".to_string())]), "where one word ends and the next begins counts");
    assert!(category_name(&both).starts_with("cursio-banner-") && category_name(&[]).starts_with("cursio-banner-"));
}

/// A poster that counts the banners it is told plain.
#[derive(Default)]
struct Told {
    plain: usize,
}

impl Poster for Told {
    fn post(&mut self, _: SystemNotification) {
        self.plain += 1;
    }

    fn dismiss(&mut self, _: &str) {}
}

#[test]
fn a_poster_that_cannot_show_a_picture_tells_the_banner_plain() {
    // The default of the trait: a recorder, and a platform with no picture, post the words and the buttons as they always did.
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    let mut told = Told::default();
    told.post_pictured(notification("cursio:2"), &look, Some(Status::Needs));
    assert_eq!(told.plain, 1);
}

#[gpui_kit::test]
fn a_run_that_is_not_one_that_posts_hands_no_picture_to_the_system_and_leaves_no_file_in_the_folder(cx: &mut gpui_kit::TestAppContext) {
    let before = std::fs::read_dir(folder()).map(|entries| entries.count()).unwrap_or(0);
    let look = look_of(VendorId::Claude, Theme::new(Appearance::Dark));
    cx.update(|cx| assert!(!post(cx, &notification("cursio:9"), &look, Some(Status::Needs)), "a build for scripts never hands a picture to the system"));
    assert_eq!(std::fs::read_dir(folder()).map(|entries| entries.count()).unwrap_or(0), before);
}
