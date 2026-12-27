use super::*;
use path::Preview;

pub(super) const PAGE: usize = 32;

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
        button(tr!("Manage projects…"), "project", Page::Project),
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
        button(tr!("Manage projects…"), "project", Page::Project),
    ]
}

pub(super) fn unavailable(retry: Page) -> Vec<Row> {
    let mut out = vec![
        note(tr!("This file or folder is no longer available."), "missing"),
        button(tr!("Retry"), "retry", retry.clone()),
    ];
    // Keep an exact retry even when several levels disappeared. Back
    // walks up within this scope or returns to the same sealed result.
    let back = match retry.origin() {
        Page::File(folder, ..) => Some(Page::Browse(folder.clone())),
        Page::Browse(folder) | Page::Filter(folder) => folder.relative.parent().map(|parent| {
            Page::Browse(Folder { relative: parent.to_owned(), ..Folder::default() })
        }),
        Page::Result(offset, id, key, Some(_), _) => Some(Page::Result(*offset, id.clone(), key.clone(), None, 0)),
        Page::Result(offset, ..) => Some(Page::Changes(*offset)),
        _ => None,
    };
    if let Some(page) = back { out.push(button(tr!("Back"), "back", page)); }
    out.push(button(tr!("Files"), "folder", Page::Browse(Folder::default())));
    out.push(button(tr!("Switch folder…"), "locations", Page::Locations));
    out
}

fn title(folder: &Path) -> String {
    crate::graphemes::middle(&folder.to_string_lossy(), 48)
}

pub(super) fn browse(root: &path::Directory, folder: Folder) -> Option<Vec<Row>> {
    let list = if folder.query.is_empty() {
        root.list(&folder.relative, &folder.extension)?
    } else {
        root.find(&folder.relative, &folder.query)?
    };
    let mut out = Vec::new();
    if let Some(parent) = folder.relative.parent() {
        let up = Folder { relative: parent.to_owned(), offset: 0, ..folder.clone() };
        out.push(button(tr!("Back"), "back", Page::Browse(up)));
    }
    let here = if folder.relative.as_os_str().is_empty() { root.path().file_name()? } else { folder.relative.as_os_str() };
    out.push(button(&format!("{} · {}", tr!("Files"), title(Path::new(here))), "folder", Page::Browse(Folder::default())));

    let find = if folder.query.is_empty() { tr!("Find a file").to_string() } else { crate::graphemes::middle(&folder.query, 44) };
    out.push(button(&find, "find", Page::Find(folder.clone())));
    if !folder.query.is_empty() {
        out.push(button(tr!("All files"), "clear", Page::Browse(Folder { query: String::new(), offset: 0, ..folder.clone() })));
    }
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
            let child = Folder { relative: folder.relative.join(name), query: String::new(), offset: 0, ..folder.clone() };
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
        button(tr!("All files"), "all", Page::Browse(Folder { query: String::new(), extension: String::new(), offset: 0, ..folder.clone() })),
    ];
    let mut extensions = std::collections::BTreeSet::new();
    for (dir, name) in list.entries {
        if !dir && let Some((_, ext)) = name.rsplit_once('.') && !ext.is_empty() {
            extensions.insert(ext.to_ascii_lowercase());
        }
    }
    for (index, extension) in extensions.into_iter().enumerate() {
        let label = format!("*.{}", crate::graphemes::middle(&extension, 44));
        out.push(button(&label, &format!("extension-{index}"), Page::Browse(Folder { query: String::new(), extension, offset: 0, ..folder.clone() })));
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
    out.push(button(tr!("Refresh"), "refresh", result(None, start)));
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

// A source line can span several menu rows. Pagination uses displayed
// rows, while chat links count source lines from one.
fn wrapped(words: &str, limit: Option<usize>) -> Option<Vec<&str>> {
    let mut lines = Vec::new();
    for line in words.lines().take(limit.unwrap_or(usize::MAX)) {
        let mut rest = line;
        while rest.len() > 56 {
            let chunk = crate::graphemes::head(rest, 56);
            if chunk.is_empty() { return None }
            if chunk.len() == rest.len() { break }
            lines.push(chunk);
            rest = &rest[chunk.len()..];
        }
        lines.push(rest);
    }
    Some(lines)
}

pub(super) fn linked_offset(content: &Preview, line: Option<usize>, start: usize) -> usize {
    let (Preview::Text(words), Some(line)) = (content, line) else { return start };
    wrapped(words, Some(line.saturating_sub(1))).map_or(0, |before| before.len() / PAGE * PAGE)
}

pub(super) fn preview(name: &str, content: Preview, start: usize, back: Page, page: impl Fn(usize) -> Page) -> Vec<Row> {
    let mut out = vec![
        button(tr!("Back"), "back", back),
        note(&crate::graphemes::middle(name, 52), "inspect"),
    ];
    out.push(button(tr!("Refresh"), "refresh", page(start)));
    match content {
        Preview::Large => out.push(note(tr!("This file is too large to preview."), "large")),
        Preview::Binary => out.push(note(tr!("Text preview is unavailable for this file."), "binary")),
        Preview::Text(words) if words.is_empty() => out.push(note(tr!("Empty file"), "empty")),
        Preview::Text(words) => {
            let Some(lines) = wrapped(&words, None) else {
                out.push(note(tr!("Text preview is unavailable for this file."), "binary"));
                return out;
            };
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
    fn missing_link_keeps_retry_and_walks_back_inside_the_same_folder() {
        let folder = Folder { relative: PathBuf::from("drafts").join("local"), ..Folder::default() };
        let page = Page::Linked(Box::new(Page::File(folder.clone(), "entry".into(), 0)), 9);
        let Page::Linked(file, 9) = pick(unavailable(page.clone()), "retry") else { panic!() };
        assert!(matches!(*file, Page::File(held, name, 0) if held.relative == folder.relative && name == "entry"));
        let back = pick(unavailable(page), "back");
        assert!(matches!(&back, Page::Browse(held) if held.relative == folder.relative));
        let up = pick(unavailable(back), "back");
        assert!(matches!(up, Page::Browse(held) if held.relative == folder.relative.parent().unwrap()));
    }

    #[test]
    fn links_count_source_lines_before_paging_wrapped_rows() {
        let words = format!("{}\n{}target", "x".repeat(90), "a\n".repeat(PAGE - 2));
        let content = Preview::Text(words);
        assert_eq!(linked_offset(&content, Some(PAGE), 0), PAGE);
        assert_eq!(linked_offset(&content, Some(1), PAGE), 0);
        assert_eq!(linked_offset(&content, None, PAGE), PAGE);
    }

    #[test]
    fn search_reopens_only_in_the_selected_directory_and_keeps_the_query() {
        let temp = std::env::temp_dir().join(format!("files-search-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        for project in ["amber", "indigo"] {
            std::fs::create_dir_all(base.join(project).join("draft")).unwrap();
            std::fs::write(base.join(project).join("draft/Δelta.txt"), project).unwrap();
        }
        for project in ["indigo", "amber", "indigo"] {
            let root = path::Directory::project(&base.join(project)).unwrap();
            let Page::Find(mut folder) = pick(browse(&root, Folder::default()).unwrap(), "find") else { panic!() };
            folder.query = "draft/Δelta.txt".into();
            let Page::File(folder, file, _) = pick(browse(&root, folder).unwrap(), "file-0") else { panic!() };
            assert_eq!(folder.query, file);
            let Preview::Text(words) = root.inspect(&file).unwrap() else { panic!() };
            assert_eq!(words, project);
            let Page::Browse(back) = pick(preview(&file, Preview::Text(words), 0, Page::Browse(folder), |_| Page::Retry), "back")
                else { panic!() };
            assert_eq!(back.query, file);
            let Page::Browse(clear) = pick(browse(&root, back).unwrap(), "clear") else { panic!() };
            assert!(clear.query.is_empty());
            let Page::Browse(mut child) = pick(browse(&root, clear).unwrap(), "dir-0") else { panic!() };
            child.query = "δEL".into();
            assert!(matches!(pick(browse(&root, child).unwrap(), "file-0"), Page::File(_, name, _) if name == "Δelta.txt"));
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn hidden_grants_do_not_shift_the_selected_project() {
        for _ in 0..2 {
            let rows = locations([Some("own".into()), None, Some("other".into())].into_iter());
            assert!(rows.iter().all(|row| row.1 != "location-1"));
            assert!(matches!(pick(rows, "location-2"), Page::Select(2)));
            assert!(matches!(pick(locations(std::iter::empty()), "project"), Page::Project));
            assert!(matches!(pick(unavailable(Page::Retry), "folder"), Page::Browse(_)));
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
    fn refresh_and_retry_hold_the_same_file_after_edits_and_deletion() {
        let temp = std::env::temp_dir().join(format!("files-refresh-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let root = path::Directory::project(&base).unwrap();
        let file = base.join("memo");
        std::fs::write(&file, "first").unwrap();
        let mut action = pick(browse(&root, Folder::default()).unwrap(), "file-0");
        for text in ["second", "third"] {
            let Page::File(folder, name, start) = action else { panic!() };
            let rows = preview(&name, root.inspect(&name).unwrap(), start, Page::Browse(folder.clone()),
                |at| Page::File(folder.clone(), name.clone(), at));
            let refresh = pick(rows, "refresh");
            std::fs::remove_file(&file).unwrap();
            assert!(root.inspect(&name).is_none());
            action = pick(unavailable(refresh), "retry");
            assert!(matches!(&action, Page::File(_, target, 0) if target == &name));
            std::fs::write(&file, text).unwrap();
            assert!(matches!(root.inspect(&name), Some(Preview::Text(value)) if value == text));
        }
        std::fs::remove_dir_all(&base).unwrap();
    }

    #[test]
    fn change_list_keeps_the_result_page_and_rechecks_missing_paths() {
        let temp = std::env::temp_dir().join(format!("files-results-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let mut names = vec!["gone".to_string(); PAGE];
        names.push("memo".to_string());
        names.push("../outside".to_string());
        let show = || results(&base, &names, PAGE, PAGE, |name, at| {
            if name.is_some() { Page::Changes(at) } else { Page::Retry }
        });
        for _ in 0..2 {
            assert!(matches!(pick(show(), "refresh"), Page::Retry));
            std::fs::write(base.join("memo"), "saved").unwrap();
            assert!(matches!(pick(show(), &format!("result-{PAGE}")), Page::Changes(PAGE)));
            assert!(show().iter().any(|row| row.1 == format!("result-{}", PAGE + 1) && row.2.is_none()));
            std::fs::remove_file(base.join("memo")).unwrap();
            assert!(show().iter().any(|row| row.1 == format!("result-{PAGE}") && row.2.is_none()));
        }
        std::fs::remove_dir(&base).unwrap();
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
