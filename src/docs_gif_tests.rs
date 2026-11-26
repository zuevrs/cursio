//! The GIFs of the pages (`docs/img/gif/`, made by `ui-kit/gif/build.sh` from a board, build60): a page shows one in an `<img>` whose
//! `alt` says in words what it shows, the file is a GIF that moves and is not heavy, and no GIF lies in the folder that no page
//! shows. Words alone would not do for a picture that moves: a reader who cannot see it, or whose reader program shows nothing, has
//! the `alt`; and a GIF that is a single frame is a still in the wrong format, which weighs more than a PNG. The pages are read from
//! the repository at the time of the test, as `docs_tests` reads them. (`docs/check_links.sh` is the other check of the pages: it
//! looks at the links and at the pictures of `docs/img` as a whole and is run by hand.)

use std::path::{Path, PathBuf};

/// The most a GIF of a page may weigh, in bytes: a page that has to fetch many megabytes is not read.
const MAX_BYTES: u64 = 3 * 1024 * 1024;
/// A GIF has to have more frames than this to be a GIF that moves.
const MORE_FRAMES_THAN: usize = 10;

fn root() -> PathBuf {
    crate::testkit::tree::root().to_path_buf()
}

/// The README and every `docs/*.md`, as (path from the root of the repository, text).
fn pages() -> Vec<(String, String)> {
    let mut found = vec!["README.md".to_string()];
    let mut names: Vec<String> = std::fs::read_dir(root().join("docs"))
        .map(|entries| entries.flatten().filter_map(|entry| entry.file_name().into_string().ok()).filter(|name| name.ends_with(".md")).collect())
        .unwrap_or_default();
    names.sort();
    found.extend(names.into_iter().map(|name| format!("docs/{name}")));
    found
        .into_iter()
        .map(|path| {
            let text = std::fs::read_to_string(root().join(&path)).unwrap_or_else(|error| panic!("{path}: {error}"));
            (path, text)
        })
        .collect()
}

/// The names of the files of `docs/img/gif/`, sorted.
fn gif_files() -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root().join("docs/img/gif"))
        .map(|entries| entries.flatten().filter_map(|entry| entry.file_name().into_string().ok()).filter(|name| name.ends_with(".gif")).collect())
        .unwrap_or_default();
    names.sort();
    names
}

/// The attributes of every `<img ...>` of a page, each as (name in lower case, value) in the order they were written. A value is in
/// double or single quotes (and may hold a `>`), or bare.
fn img_tags(text: &str) -> Vec<Vec<(String, String)>> {
    let mut tags = Vec::new();
    let bytes = text.as_bytes();
    // Lower case for the search only: a letter that is not ASCII keeps its bytes, so the places in it are the places in the text.
    let lower = text.to_ascii_lowercase();
    let mut from = 0;
    while let Some(found) = lower[from..].find("<img") {
        let mut at = from + found + 4;
        from = at;
        if !bytes.get(at).is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'/' || *byte == b'>') {
            continue; // `<imgx` is no image
        }
        let mut attributes = Vec::new();
        loop {
            while bytes.get(at).is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'/') {
                at += 1;
            }
            if at >= bytes.len() || bytes[at] == b'>' {
                break;
            }
            let name_from = at;
            while bytes.get(at).is_some_and(|byte| !byte.is_ascii_whitespace() && !matches!(byte, b'=' | b'>' | b'/')) {
                at += 1;
            }
            let name = text[name_from..at].to_ascii_lowercase();
            while bytes.get(at).is_some_and(|byte| byte.is_ascii_whitespace()) {
                at += 1;
            }
            let mut value = String::new();
            if bytes.get(at) == Some(&b'=') {
                at += 1;
                while bytes.get(at).is_some_and(|byte| byte.is_ascii_whitespace()) {
                    at += 1;
                }
                match bytes.get(at) {
                    Some(&quote) if quote == b'"' || quote == b'\'' => {
                        let value_from = at + 1;
                        let close = text[value_from..].find(quote as char).map_or(bytes.len(), |end| value_from + end);
                        value = text[value_from..close].to_string();
                        at = (close + 1).min(bytes.len());
                    }
                    _ => {
                        let value_from = at;
                        while bytes.get(at).is_some_and(|byte| !byte.is_ascii_whitespace() && *byte != b'>') {
                            at += 1;
                        }
                        value = text[value_from..at].to_string();
                    }
                }
            }
            if name.is_empty() {
                at += 1; // a stray `=`: go on
            } else {
                attributes.push((name, value));
            }
        }
        from = at;
        tags.push(attributes);
    }
    tags
}

fn attribute<'a>(tag: &'a [(String, String)], name: &str) -> Option<&'a str> {
    tag.iter().find(|(key, _)| key == name).map(|(_, value)| value.as_str())
}

/// How many images a GIF holds, read block by block to its trailer: a `0x2C` inside the data of a block is no image descriptor.
/// `None` when it is no GIF that ends as one.
fn frames_of(bytes: &[u8]) -> Option<usize> {
    fn skip_sub_blocks(bytes: &[u8], mut at: usize) -> Option<usize> {
        loop {
            let size = *bytes.get(at)? as usize;
            at += 1 + size;
            if size == 0 {
                return Some(at);
            }
        }
    }
    fn table_of(packed: u8) -> usize {
        if packed & 0x80 != 0 { 3 * (1usize << ((packed & 7) + 1)) } else { 0 }
    }
    if bytes.len() < 13 || !bytes.starts_with(b"GIF8") {
        return None;
    }
    let mut at = 13 + table_of(bytes[10]);
    let mut frames = 0;
    loop {
        match *bytes.get(at)? {
            0x3B => return Some(frames),
            // An extension: its label, then its data in blocks.
            0x21 => at = skip_sub_blocks(bytes, at + 2)?,
            // An image: its descriptor of nine bytes, a table of its own maybe, the smallest code size, and its data in blocks.
            0x2C => {
                let packed = *bytes.get(at + 9)?;
                at = skip_sub_blocks(bytes, at + 10 + table_of(packed) + 1)?;
                frames += 1;
            }
            _ => return None,
        }
    }
}

/// What is wrong with the file of a GIF that a page shows (`shown` is how the page names it): nothing is said of a good one.
fn file_problems(path: &Path, shown: &str) -> Vec<String> {
    let Ok(bytes) = std::fs::read(path) else {
        return vec![format!("{shown} is shown, and there is no such file")];
    };
    let mut problems = Vec::new();
    if !bytes.starts_with(b"GIF89a") {
        problems.push(format!("{shown} does not begin with GIF89a: it is no animated GIF"));
    }
    if bytes.len() as u64 > MAX_BYTES {
        problems.push(format!("{shown} is {} bytes, more than {MAX_BYTES}", bytes.len()));
    }
    match frames_of(&bytes) {
        None => problems.push(format!("{shown} cannot be read to its end as a GIF")),
        Some(frames) if frames <= MORE_FRAMES_THAN => {
            problems.push(format!("{shown} has {frames} frames: a GIF that moves has more than {MORE_FRAMES_THAN}"));
        }
        Some(_) => {}
    }
    problems
}

/// What is wrong with the `<img>` of a GIF: its words.
fn tag_problems(tag: &[(String, String)], shown: &str) -> Vec<String> {
    match attribute(tag, "alt") {
        Some(words) if !words.trim().is_empty() => Vec::new(),
        _ => vec![format!("the <img> of {shown} has no alt, or an empty one: it says in words what the GIF shows")],
    }
}

/// Every problem of the GIFs that the pages show: each `<img>` whose source is a GIF, and each GIF of the folder that a page names
/// in some other way than an `<img>` (a Markdown picture has no way to say a fuller alt, so it is not allowed for a GIF).
fn problems_of_pages(pages: &[(String, String)], gifs: &[String], root: &Path) -> Vec<String> {
    let mut problems = Vec::new();
    for (page, text) in pages {
        let folder = Path::new(page).parent().unwrap_or(Path::new(""));
        let tags = img_tags(text);
        for tag in &tags {
            let Some(src) = attribute(tag, "src").filter(|src| src.ends_with(".gif") && !src.starts_with("http")) else {
                continue;
            };
            let shown = format!("{page}: {src}");
            problems.extend(file_problems(&root.join(folder).join(src), &shown));
            problems.extend(tag_problems(tag, &shown));
        }
        for name in gifs {
            let named = format!("img/gif/{name}");
            let in_an_img = tags.iter().any(|tag| attribute(tag, "src").is_some_and(|src| src.ends_with(&named)));
            if text.contains(&named) && !in_an_img {
                problems.push(format!("{page} names {named} outside an <img>: a GIF is shown with an <img> that has an alt"));
            }
        }
    }
    problems
}

/// The GIFs of the folder that no page names.
fn unnamed(pages: &[(String, String)], gifs: &[String]) -> Vec<String> {
    gifs.iter().filter(|name| !pages.iter().any(|(_, text)| text.contains(&format!("img/gif/{name}")))).cloned().collect()
}

/// The pages that name a GIF: those that show one (`pages()`) and `CONTRIBUTING.md`, whose "Pictures" section links, and does not show, the GIFs that no page shows.
/// Mended to the new fact (A881): the README is a calm first page of stills, so `hero.gif` and `manager-board.gif` are shown by no page; they are kept, and a link
/// there is how a page names a GIF it does not show (a page that SHOWS one is still held to an `<img>` with an `alt`, by `pages()` and `problems_of_pages`).
fn naming_pages() -> Vec<(String, String)> {
    let mut found = pages();
    let path = "CONTRIBUTING.md";
    found.push((path.to_string(), std::fs::read_to_string(root().join(path)).unwrap_or_else(|error| panic!("{path}: {error}"))));
    found
}

#[test]
fn every_gif_a_page_shows_is_a_gif_that_moves_and_has_words() {
    let pages = pages();
    let problems = problems_of_pages(&pages, &gif_files(), &root());
    assert!(problems.is_empty(), "the GIFs of the pages:\n{}", problems.join("\n"));
    // The test must have looked at something: the guide shows GIFs, and the README shows none. Mended to the new fact (A881): the README used to be the
    // page that showed them, and this line asked for at least one there; the first page shows stills only now (`launch/check_readme.sh` holds the same).
    let gif_tags = |text: &str| img_tags(text).iter().filter(|tag| attribute(tag, "src").is_some_and(|src| src.ends_with(".gif"))).count();
    let readme = &pages[0].1;
    assert_eq!(gif_tags(readme), 0, "README.md shows a GIF: the first page shows stills, and the GIFs stay in docs/img/gif");
    let shown: usize = pages.iter().map(|(_, text)| gif_tags(text)).sum();
    assert!(shown > 0, "no page shows a GIF: the guide shows the abilities of Cursio as GIFs (docs/img/gif)");
}

#[test]
fn every_gif_of_the_folder_is_named_by_the_readme_or_the_guide() {
    // The name of the test is older than the new fact (A881): a GIF is named by a page that shows it or by `CONTRIBUTING.md`, which links the two that no page shows.
    let missing = unnamed(&naming_pages(), &gif_files());
    assert!(missing.is_empty(), "docs/img/gif holds GIFs that README.md, docs/*.md and CONTRIBUTING.md do not name: {missing:?}");
}

/// A GIF of the smallest kind: a header, a table of two colours, and for each of `frames` a graphic control extension and an image
/// of one pixel whose data holds the byte `0x2C` (which the reader must not take for an image).
fn tiny_gif(frames: usize) -> Vec<u8> {
    let mut gif = b"GIF89a".to_vec();
    gif.extend([1, 0, 1, 0, 0x80, 0, 0]); // 1 x 1, a global table of two colours
    gif.extend([0, 0, 0, 255, 255, 255]);
    for _ in 0..frames {
        gif.extend([0x21, 0xF9, 4, 0, 10, 0, 0, 0]); // graphic control extension
        gif.extend([0x2C, 0, 0, 0, 0, 1, 0, 1, 0, 0]); // image descriptor
        gif.extend([2, 3, 0x2C, 0x2C, 0x2C, 0]); // the smallest code size, one block of three bytes, its end
    }
    gif.push(0x3B);
    gif
}

#[test]
fn the_frames_of_a_gif_are_its_images_and_not_the_bytes_that_look_like_one() {
    assert_eq!(frames_of(&tiny_gif(0)), Some(0));
    assert_eq!(frames_of(&tiny_gif(1)), Some(1));
    assert_eq!(frames_of(&tiny_gif(11)), Some(11));
    let mut cut = tiny_gif(3);
    cut.pop();
    assert_eq!(frames_of(&cut), None, "a GIF with no trailer is not read to its end");
    assert_eq!(frames_of(b"not a gif at all"), None);
}

#[test]
fn an_img_is_read_with_its_quotes_and_its_alt() {
    let text = "<p>\n<img alt=\"A > B, and 'it'\" src=\"docs/img/gif/a.gif\">\n<IMG SRC='x.png' alt = ''/>\n<imgx src=\"no.gif\">\n<img src=b.gif>";
    let tags = img_tags(text);
    assert_eq!(tags.len(), 3);
    assert_eq!(attribute(&tags[0], "alt"), Some("A > B, and 'it'"));
    assert_eq!(attribute(&tags[0], "src"), Some("docs/img/gif/a.gif"));
    assert_eq!(attribute(&tags[1], "src"), Some("x.png"));
    assert_eq!(attribute(&tags[1], "alt"), Some(""));
    assert_eq!(attribute(&tags[2], "src"), Some("b.gif"));
    assert_eq!(attribute(&tags[2], "alt"), None);
}

#[test]
fn a_page_that_shows_a_gif_badly_is_told_what_is_wrong() {
    let folder = std::env::temp_dir().join(format!("cursio-docs-gif-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("docs/img/gif")).unwrap();
    std::fs::write(folder.join("docs/img/gif/good.gif"), tiny_gif(11)).unwrap();
    std::fs::write(folder.join("docs/img/gif/still.gif"), tiny_gif(1)).unwrap();
    std::fs::write(folder.join("docs/img/gif/old.gif"), b"GIF87a".iter().chain(&tiny_gif(11)[6..]).copied().collect::<Vec<u8>>()).unwrap();
    let gifs: Vec<String> = ["good.gif", "old.gif", "still.gif"].map(String::from).to_vec();
    let page = |text: &str| vec![("README.md".to_string(), text.to_string())];

    let good = page("<img alt=\"A moving thing\" src=\"docs/img/gif/good.gif\">");
    assert_eq!(problems_of_pages(&good, &gifs, &folder), Vec::<String>::new());

    let no_alt = problems_of_pages(&page("<img src=\"docs/img/gif/good.gif\">"), &gifs, &folder);
    assert_eq!(no_alt.len(), 1);
    assert!(no_alt[0].contains("no alt"), "{no_alt:?}");
    assert_eq!(problems_of_pages(&page("<img alt=\"  \" src=\"docs/img/gif/good.gif\">"), &gifs, &folder).len(), 1);

    let still = problems_of_pages(&page("<img alt=\"A still\" src=\"docs/img/gif/still.gif\">"), &gifs, &folder);
    assert!(still.iter().any(|problem| problem.contains("1 frames")), "{still:?}");
    let old = problems_of_pages(&page("<img alt=\"Old\" src=\"docs/img/gif/old.gif\">"), &gifs, &folder);
    assert!(old.iter().any(|problem| problem.contains("GIF89a")), "{old:?}");
    let gone = problems_of_pages(&page("<img alt=\"Gone\" src=\"docs/img/gif/gone.gif\">"), &gifs, &folder);
    assert!(gone.iter().any(|problem| problem.contains("no such file")), "{gone:?}");

    let markdown = problems_of_pages(&page("![A moving thing](docs/img/gif/good.gif)"), &gifs, &folder);
    assert!(markdown.iter().any(|problem| problem.contains("outside an <img>")), "{markdown:?}");

    assert_eq!(unnamed(&good, &gifs), ["old.gif", "still.gif"]);
    std::fs::remove_dir_all(&folder).unwrap();
}
