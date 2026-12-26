use super::*;
use path::Preview;

const PAGE: usize = 32;

fn button(label: &str, key: &str, page: Page) -> Row {
    Row(label.to_owned(), key.to_owned(), Some(page))
}

fn note(label: &str, key: &str) -> Row {
    Row(label.to_owned(), key.to_owned(), None)
}

fn pages(out: &mut Vec<Row>, offset: usize, total: usize, page: impl Fn(usize) -> Page) {
    if offset > 0 {
        out.push(button(tr!("Previous"), "previous", page(offset.saturating_sub(PAGE))));
    }
    if offset + PAGE < total {
        out.push(button(tr!("Next"), "next", page(offset + PAGE)));
    }
}

// Keep original indices across hidden grants. The Workspace rechecks the
// revision and the selected grant before starting a read.
pub(super) fn locations(labels: impl Iterator<Item = Option<String>>) -> Vec<Row> {
    let mut out = vec![
        button(tr!("Back"), "back", Page::Browse(Folder::default())),
        button(tr!("Manage Projects…"), "project", Page::Project),
    ];
    for (index, label) in labels.enumerate() {
        if let Some(label) = label {
            out.push(button(&label, &format!("location-{index}"), Page::Select(index)));
        }
    }
    out
}

pub(super) fn missing_location(index: usize) -> Vec<Row> {
    vec![
        note(tr!("This file or folder is no longer available."), "missing"),
        button(tr!("Retry"), "retry", Page::Select(index)),
        button(tr!("Switch folder…"), "locations", Page::Locations),
        button(tr!("Manage Projects…"), "project", Page::Project),
    ]
}

pub(super) fn unavailable() -> Vec<Row> {
    vec![
        note(tr!("This file or folder is no longer available."), "missing"),
        button(tr!("Files"), "folder", Page::Browse(Folder::default())),
        button(tr!("Switch folder…"), "locations", Page::Locations),
    ]
}

fn title(folder: &Path) -> String {
    crate::graphemes::middle(&folder.to_string_lossy(), 48)
}

pub(super) fn browse(root: &path::Directory, folder: Folder) -> Option<Vec<Row>> {
    let list = root.list(&folder.relative, &folder.extension)?;
    let mut out = Vec::new();
    if let Some(parent) = folder.relative.parent() {
        let up = Folder { relative: parent.to_owned(), offset: 0, ..folder.clone() };
        out.push(button(tr!("Back"), "back", Page::Browse(up)));
    }
    let here = if folder.relative.as_os_str().is_empty() { root.path().file_name()? } else { folder.relative.as_os_str() };
    out.push(button(&format!("{} · {}", tr!("Files"), title(Path::new(here))), "folder", Page::Browse(Folder::default())));

    let filter = if folder.extension.is_empty() { tr!("Filter").to_string() } else { format!("*.{}", folder.extension) };
    out.push(button(&filter, "filter", Page::Filter(folder.clone())));
    out.push(button(tr!("Refresh"), "refresh", Page::Browse(folder.clone())));
    let count = list.entries.len();
    let offset = folder.offset.min(count.saturating_sub(1) / PAGE * PAGE);
    if count == 0 { out.push(note(tr!("No matching files"), "empty")); }
    if list.limited { out.push(note(tr!("Only the first 4,096 entries were scanned."), "limited")); }
    for (index, (directory, name)) in list.entries.into_iter().skip(offset).take(PAGE).enumerate() {
        let short = crate::graphemes::middle(&name, 48);
        if directory {
            let child = Folder { relative: folder.relative.join(name), offset: 0, ..folder.clone() };
            out.push(button(&format!("{short}/"), &format!("dir-{index}"), Page::Browse(child)));
        } else {
            out.push(button(&short, &format!("file-{index}"), Page::File(folder.clone(), name, 0)));
        }
    }
    pages(&mut out, offset, count, |offset| Page::Browse(Folder { offset, ..folder.clone() }));
    Some(out)
}

pub(super) fn filters(root: &path::Directory, folder: Folder) -> Option<Vec<Row>> {
    let list = root.list(&folder.relative, "")?;
    let mut out = vec![
        button(tr!("Back"), "back", Page::Browse(folder.clone())),
        button(tr!("All files"), "all", Page::Browse(Folder { extension: String::new(), offset: 0, ..folder.clone() })),
    ];
    let mut extensions = std::collections::BTreeSet::new();
    for (dir, name) in list.entries {
        if !dir && let Some((_, ext)) = name.rsplit_once('.') && !ext.is_empty() {
            extensions.insert(ext.to_ascii_lowercase());
        }
    }
    for (index, extension) in extensions.into_iter().enumerate() {
        let label = format!("*.{}", crate::graphemes::middle(&extension, 44));
        out.push(button(&label, &format!("extension-{index}"), Page::Browse(Folder { extension, offset: 0, ..folder.clone() })));
    }
    Some(out)
}

pub(super) fn changes(tasks: &[&Operation], offset: usize) -> Vec<Row> {
    let mut out = vec![button(tr!("Files"), "folder", Page::Browse(Folder::default()))];
    if tasks.is_empty() { out.push(note(tr!("No saved file changes"), "empty")); }
    for (index, task) in tasks.iter().skip(offset).take(PAGE).enumerate() {
        let Some(key) = identity(task) else { continue };
        let label = crate::report::redact(&task.title);
        let page = Page::Result(offset, task.id.clone(), key, None, 0);
        out.push(button(&crate::graphemes::middle(&label, 48), &format!("task-{index}"), page));
    }
    pages(&mut out, offset, tasks.len(), Page::Changes);
    out
}

pub(super) fn results(root: &Path, names: &[String], offset: usize, start: usize, result: impl Fn(Option<String>, usize) -> Page) -> Vec<Row> {
    let mut out = vec![button(tr!("Back"), "back", Page::Changes(offset))];
    for (index, file) in names.iter().skip(start).take(PAGE).enumerate() {
        let key = format!("result-{}", start + index);
        if path::resolve(root, file).is_some() {
            out.push(button(&crate::graphemes::middle(file, 54), &key, result(Some(file.clone()), start)));
        } else {
            out.push(note(tr!("This file or folder is no longer available."), &key));
        }
    }
    pages(&mut out, start, names.len(), |at| result(None, at));
    out
}

pub(super) fn preview(name: &str, content: Preview, start: usize, back: Page, page: impl Fn(usize) -> Page) -> Vec<Row> {
    let mut out = vec![
        button(tr!("Back"), "back", back),
        note(&crate::graphemes::middle(name, 52), "inspect"),
    ];
    match content {
        Preview::Large => out.push(note(tr!("This file is too large to preview."), "large")),
        Preview::Binary => out.push(note(tr!("Text preview is unavailable for this file."), "binary")),
        Preview::Text(words) if words.is_empty() => out.push(note(tr!("Empty file"), "empty")),
        Preview::Text(words) => {
            let mut lines = Vec::new();
            for line in words.lines() {
                let mut rest = line;
                while rest.len() > 56 {
                    let chunk = crate::graphemes::head(rest, 56);
                    if chunk.is_empty() {
                        out.push(note(tr!("Text preview is unavailable for this file."), "binary"));
                        return out;
                    }
                    if chunk.len() == rest.len() { break }
                    lines.push(chunk);
                    rest = &rest[chunk.len()..];
                }
                lines.push(rest);
            }
            let at = start.min(lines.len().saturating_sub(1) / PAGE * PAGE);
            pages(&mut out, at, lines.len(), page);
            for (index, line) in lines.into_iter().skip(at).take(PAGE).enumerate() {
                out.push(note(&line.replace('\t', "    "), &format!("line-{index}")));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pick(rows: Vec<Row>, key: &str) -> Page {
        rows.into_iter().find(|row| row.1 == key).unwrap().2.unwrap()
    }

    #[test]
    fn hidden_grants_do_not_shift_the_selected_project() {
        for _ in 0..2 {
            let rows = locations([Some("own".into()), None, Some("other".into())].into_iter());
            assert!(rows.iter().all(|row| row.1 != "location-1"));
            assert!(matches!(pick(rows, "location-2"), Page::Select(2)));
            assert!(matches!(pick(locations(std::iter::empty()), "project"), Page::Project));
            assert!(matches!(pick(unavailable(), "folder"), Page::Browse(_)));
            assert!(matches!(pick(missing_location(2), "retry"), Page::Select(2)));
        }
    }

    #[test]
    fn filter_open_return_and_clear_twice() {
        let temp = std::env::temp_dir().join(format!("files-flow-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let root = crate::os_fs::canonical(&temp).unwrap();
        std::fs::write(root.join("code.rs"), "mod check;").unwrap();
        std::fs::write(root.join("note.txt"), "review").unwrap();
        let root = path::Directory::project(&root).unwrap();
        for _ in 0..2 {
            let Page::Filter(folder) = pick(browse(&root, Folder::default()).unwrap(), "filter") else { panic!() };
            let options = filters(&root, folder).unwrap();
            let folder = options.into_iter().find_map(|row| match row.2 {
                Some(Page::Browse(folder)) if folder.extension == "rs" => Some(folder),
                _ => None,
            }).unwrap();
            let Page::File(folder, file, _) = pick(browse(&root, folder).unwrap(), "file-0") else { panic!() };
            let text = root.inspect(&file).unwrap();
            let rows = preview(&file, text, 0, Page::Browse(folder), |_| Page::Retry);
            let Page::Browse(back) = pick(rows, "back") else { panic!() };
            assert_eq!(back.extension, "rs");
            let Page::Browse(all) = pick(filters(&root, back).unwrap(), "all") else { panic!() };
            assert!(all.extension.is_empty());
        }
        std::fs::remove_dir_all(root.path()).unwrap();
    }

    #[test]
    fn paging_inspection_returns_to_the_same_offset() {
        let data = "row\n".repeat(90);
        for (start, action, expected) in [(0, "next", PAGE), (PAGE, "previous", 0)] {
            let lines = preview("file", Preview::Text(data.clone()), start, Page::Retry, Page::Changes);
            assert!(matches!(pick(lines, action), Page::Changes(at) if at == expected));
        }
    }
}
