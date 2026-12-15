//! The picture that a row of a read read (`build227`, L3). An agent that reads `shot.png` is told by its tool what is in it, and the Thread showed the row `Read
//! shot.png` with nothing to open: the picture that the agent saw was the one thing the row could not show. Now such a row opens to the picture, as the card of
//! a tool that sends one does (`tool_pictures`), and only while it is open: a shut row asks nothing of the disk.
//!
//! Which files: the ones that the title of the row names by the name of a picture (`names_in`, four at most), and each only where `judge` lets it be drawn. A
//! title is what the agent wrote, so the path in it is nobody's word to trust: it is followed to where it leads (its links and its `..`), and the picture is drawn only
//! from inside the folder that the Thread works in or a place that the agent keeps its own files in (`vendors::own_files`), as a regular file that is a picture
//! and is no bigger than the Thread draws (`PROSE_FILE_MOST`). Nothing is fetched from the network and nothing is read from another computer.

use super::*;

/// What a row of a read says of a file that it read and that has the name of a picture.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Verdict {
    /// A picture of this computer inside what the Thread may look at: where it is, once the links and the `..` on its way are followed.
    Draw(PathBuf),
    /// A picture that is bigger than the Thread draws: said so, and not read.
    TooBig,
    /// Anything else: it is not here, is no picture, lies outside the folder of the Thread and the agent's own places, or is on another computer.
    Unavailable,
}

/// Whether a file has the name of a picture.
fn has_picture_name(word: &str) -> bool {
    Path::new(word)
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| PICTURE_EXTENSIONS.iter().any(|known| extension.eq_ignore_ascii_case(known)))
}

/// The files that the title of a read names by the name of a picture, at most `MOST`: a name in quotes or ticks (it may have blanks in it), or else each word of the
/// title that is one (`shot.png:12` is a place in a file, and the place is cut off), and no address with a scheme. No disk is asked: the row asks it at each frame, to know
/// whether it opens.
pub(crate) fn names_in(title: &str) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for quote in ['"', '`'] {
        for (at, piece) in title.split(quote).enumerate() {
            let piece = piece.trim();
            if at % 2 == 1 && has_picture_name(piece) && !piece.contains("://") && !names.iter().any(|name| name == piece) {
                names.push(piece.to_string());
            }
        }
    }
    if names.is_empty() {
        let bare = |c: char| matches!(c, ',' | ';' | '(' | ')' | '[' | ']' | '<' | '>');
        for word in title.split_whitespace() {
            let word = word.trim_matches(bare).trim_end_matches(|c: char| c.is_ascii_digit() || c == ':');
            // An address is no file of this computer: nothing is fetched.
            if has_picture_name(word) && !word.contains("://") && !names.iter().any(|name| name == word) {
                names.push(word.to_string());
            }
        }
    }
    names.truncate(MOST);
    names
}

/// What the row says of one of the files that its title names. `folder` is the folder that the Thread works in, `home` the person's own (a `~` is read from it),
/// `here` says that the agent runs on this computer (a Thread of another one names files of that one's disk), and `own` whether a place is one that an agent keeps
/// its own files in.
pub(super) fn judge(name: &str, folder: Option<&Path>, home: Option<&Path>, here: bool, own: &dyn Fn(&Path) -> bool) -> Verdict {
    if !here {
        return Verdict::Unavailable;
    }
    let named = match crate::projects::expand_root(name, home) {
        Some(path) => path,
        None => match folder {
            Some(folder) => folder.join(name),
            None => return Verdict::Unavailable,
        },
    };
    // Nothing is read from another computer: a share or a device of Windows is not asked about, unless it is below the folder of the Thread or the person's home (which may be on a share). To ask is to go to the
    // network with the name of the person, at each frame of a row that is open, and to wait for it on the thread of the window.
    if crate::os_fs::is_far_from(&named, folder) && crate::os_fs::is_far_from(&named, home) {
        return Verdict::Unavailable;
    }
    // What the disk says of the name is asked in ONE question, on a thread of the disk's own and waited for a blink (`stuck_disk`): the row asks it at every frame while it is open, and a folder that does not
    // answer must not hold one. Where it does not, the row says what it said the last time it was answered, and nothing for a name that it never was.
    let key = (named, folder.map(Path::to_path_buf));
    let asked = key.clone();
    let Some(seen) = crate::stuck_disk::looked_in("picture", &key.0, move || read_seen(&asked.0, asked.1.as_deref())) else {
        return recalled(&key).unwrap_or(Verdict::Unavailable);
    };
    let verdict = match seen {
        None => Verdict::Unavailable,
        Some(seen) if !seen.inside && !own(&seen.real) => Verdict::Unavailable,
        Some(seen) if !seen.is_file => Verdict::Unavailable,
        Some(seen) if seen.len > PROSE_FILE_MOST => Verdict::TooBig,
        Some(seen) if file_pixels(&seen.real).is_none() => Verdict::Unavailable,
        Some(seen) => Verdict::Draw(seen.real),
    };
    remember(key, &verdict);
    verdict
}

/// What the disk says of a file that the title of a read names.
struct Seen {
    /// Where the name leads when its links and its `..` are followed: that is what is looked at, and what is drawn.
    real: PathBuf,
    /// Whether that lies inside the folder of the Thread.
    inside: bool,
    is_file: bool,
    len: u64,
}

/// `Seen` as the disk answers it, on its own thread: none for a name that leads nowhere or that cannot be looked at.
fn read_seen(named: &Path, folder: Option<&Path>) -> Option<Seen> {
    let real = named.canonicalize().ok()?;
    let inside = folder.and_then(|folder| folder.canonicalize().ok()).is_some_and(|folder| real.starts_with(folder));
    let meta = std::fs::metadata(&real).ok()?;
    Some(Seen { real, inside, is_file: meta.is_file(), len: meta.len() })
}

/// A verdict that was told for a file, by the name and the folder of the Thread it was told in.
type Told = ((PathBuf, Option<PathBuf>), Verdict);

/// The verdicts that were told while the disk answered, by the name and the folder of the Thread, the last few: what a row says of a file whose disk has stopped answering.
static KEPT_VERDICTS: std::sync::Mutex<Vec<Told>> = std::sync::Mutex::new(Vec::new());
const KEPT_VERDICTS_MOST: usize = 32;

fn remember(key: (PathBuf, Option<PathBuf>), verdict: &Verdict) {
    if let Ok(mut kept) = KEPT_VERDICTS.lock() {
        kept.retain(|(known, _)| *known != key);
        kept.insert(0, (key, verdict.clone()));
        kept.truncate(KEPT_VERDICTS_MOST);
    }
}

fn recalled(key: &(PathBuf, Option<PathBuf>)) -> Option<Verdict> {
    KEPT_VERDICTS.lock().ok()?.iter().find(|(known, _)| known == key).map(|(_, verdict)| verdict.clone())
}

/// The pictures of the row of a read, as thumbnails in the inset of the lines above them (`tool_pictures`): one for each file that its title names, and in the place
/// of one that cannot be drawn a quiet line that says so, and says nothing of the path.
#[allow(clippy::too_many_arguments)]
pub(crate) fn read_pictures(
    names: &[String],
    ix: usize,
    theme: Theme,
    folder: Option<&Path>,
    here: bool,
    after_words: bool,
    door: &WeakEntity<ChatView>,
) -> Div {
    let home = crate::procinfo::home();
    let own = |path: &Path| crate::vendors::own_files::is_agents_own(&path.display().to_string(), "");
    let thumbs = names.iter().take(MOST).enumerate().map(|(at, name)| match judge(name, folder, home.as_deref(), here, &own) {
        Verdict::Draw(path) => tool_thumb_file(path, ix, at, theme, door),
        Verdict::TooBig => tool_said(format!("chat-toolpic-{ix}-{at}-toobig"), tr!("Picture too large to show"), theme),
        Verdict::Unavailable => tool_unavailable(format!("chat-toolpic-{ix}-{at}-unavailable"), theme),
    });
    let above = if after_words { S2 } else { 0.0 };
    div().w_full().flex().flex_wrap().items_start().gap(px(S2)).px(px(S3)).pt(px(above)).pb(px(S1)).children(thumbs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        crate::testkit::scratch::fresh(&format!("read-pictures-{name}"))
    }

    fn picture_at(path: &Path) {
        std::fs::write(path, crate::term_images::encode_uncompressed_png(30, 30, 6, &vec![200u8; 30 * 30 * 4]).unwrap()).unwrap();
    }

    fn nobody_owns(_: &Path) -> bool {
        false
    }

    #[test]
    fn a_title_names_the_pictures_it_says_by_their_names_and_no_more_than_four() {
        assert_eq!(names_in("Read shot.png"), ["shot.png"]);
        assert_eq!(names_in("Read /Users/me/proj/docs/logo.JPEG"), ["/Users/me/proj/docs/logo.JPEG"]);
        assert_eq!(names_in("Read `my pictures/a b.png` (lines 1-4)"), ["my pictures/a b.png"]);
        assert_eq!(names_in("Read \"/tmp/x y/z.webp\""), ["/tmp/x y/z.webp"]);
        assert_eq!(names_in("Read a.png, b.gif and c.jpg"), ["a.png", "b.gif", "c.jpg"]);
        assert_eq!(names_in("Read a.png a.png"), ["a.png"], "a file said twice is one");
        let many = (0..9).map(|n| format!("p{n}.png")).collect::<Vec<_>>().join(" ");
        assert_eq!(names_in(&format!("Read {many}")).len(), MOST);
        for title in ["Read src/main.rs", "Read notes.txt", "Read picture.png.bak", "Read png", "Read .png", "", "Read https://example.com/a.png", "Read https://example.com/a.png?x=1"] {
            assert!(names_in(title).is_empty(), "{title:?}: {:?}", names_in(title));
        }
        assert_eq!(names_in("Read shot.png:12"), ["shot.png"], "a place in a file is the file");
    }

    #[test]
    fn a_picture_inside_the_folder_is_drawn_by_a_relative_or_a_whole_name_and_where_a_link_leads() {
        let folder = scratch("inside");
        std::fs::create_dir_all(folder.join("docs")).unwrap();
        picture_at(&folder.join("docs/shot.png"));
        let real = folder.join("docs/shot.png").canonicalize().unwrap();
        for name in ["docs/shot.png", "./docs/shot.png", "docs/../docs/shot.png"] {
            assert_eq!(judge(name, Some(&folder), None, true, &nobody_owns), Verdict::Draw(real.clone()), "{name}");
        }
        let whole = folder.join("docs/shot.png").display().to_string();
        assert_eq!(judge(&whole, Some(&folder), None, true, &nobody_owns), Verdict::Draw(real.clone()));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&real, folder.join("link.png")).unwrap();
            assert_eq!(judge("link.png", Some(&folder), None, true, &nobody_owns), Verdict::Draw(real), "a link inside that leads inside");
        }
    }

    #[test]
    fn a_name_that_leads_out_of_the_folder_is_not_drawn_whichever_way_it_climbs_out() {
        let parent = scratch("outside");
        let folder = parent.join("work");
        std::fs::create_dir_all(folder.join("inner")).unwrap();
        picture_at(&parent.join("outside.png"));
        let climbing = folder.join("inner/../../outside.png").display().to_string();
        let whole = parent.join("outside.png").display().to_string();
        for name in ["../outside.png", "inner/../../outside.png", climbing.as_str(), whole.as_str()] {
            assert_eq!(judge(name, Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "{name}");
        }
        // The same file is drawn where it is the agent's own place, and where the folder is the one that holds it.
        assert!(matches!(judge("../outside.png", Some(&folder), None, true, &|_| true), Verdict::Draw(_)));
        assert!(matches!(judge("outside.png", Some(&parent), None, true, &nobody_owns), Verdict::Draw(_)));
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(parent.join("outside.png"), folder.join("link.png")).unwrap();
            assert_eq!(judge("link.png", Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "a link that leads out is where it leads");
        }
    }

    #[test]
    fn a_folder_that_does_not_answer_holds_no_frame_and_the_row_says_what_it_said_before_or_nothing() {
        let folder = scratch("stuck");
        picture_at(&folder.join("seen.png"));
        picture_at(&folder.join("new.png"));
        let seen = judge("seen.png", Some(&folder), None, true, &nobody_owns);
        assert!(matches!(seen, Verdict::Draw(_)), "the picture that was looked at while the folder answered: {seen:?}");
        let place = crate::stuck_disk::place_of("picture", &folder);
        let release = crate::testkit::stuck_disk::hold_out(&place);
        let began = std::time::Instant::now();
        assert_eq!(judge("new.png", Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "a file that was never looked at is not known to be a picture");
        assert_eq!(judge("seen.png", Some(&folder), None, true, &nobody_owns), seen, "and the one that was is what it was");
        assert!(began.elapsed() < crate::testkit::slack_for(std::time::Duration::from_millis(500)), "the folder held the row");
        release.send(()).unwrap();
        crate::testkit::stuck_disk::until_back(&place);
        assert!(matches!(judge("new.png", Some(&folder), None, true, &nobody_owns), Verdict::Draw(_)), "it is looked at again once the folder has answered");
    }

    #[test]
    fn what_is_no_picture_or_is_not_here_or_is_too_big_says_so_and_says_no_more() {
        let folder = scratch("kinds");
        std::fs::write(folder.join("notes.png"), "this is a note and no picture").unwrap();
        std::fs::create_dir_all(folder.join("folder.png")).unwrap();
        let big = std::fs::File::create(folder.join("big.png")).unwrap();
        big.set_len(40 * 1024 * 1024).unwrap();
        picture_at(&folder.join("small.png"));
        assert_eq!(judge("notes.png", Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "a note with the name of a picture");
        assert_eq!(judge("folder.png", Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "a folder");
        assert_eq!(judge("missing.png", Some(&folder), None, true, &nobody_owns), Verdict::Unavailable, "a file that is not there");
        assert_eq!(judge("big.png", Some(&folder), None, true, &nobody_owns), Verdict::TooBig, "forty megabytes");
        assert_eq!(judge("small.png", Some(&folder), None, false, &nobody_owns), Verdict::Unavailable, "the agent is on another computer");
        assert_eq!(judge("small.png", None, None, true, &nobody_owns), Verdict::Unavailable, "a Thread with no folder draws no relative name");
        assert!(matches!(judge("small.png", Some(&folder), None, true, &nobody_owns), Verdict::Draw(_)));
        // A `~` is the person's own home folder and nothing else.
        assert!(matches!(judge("~/small.png", None, Some(&folder), true, &|_| true), Verdict::Draw(_)));
        assert_eq!(judge("~/small.png", None, None, true, &|_| true), Verdict::Unavailable);
    }
}
