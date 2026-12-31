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
    let mut out = Vec::new();
    for (index, label) in labels.enumerate() {
        if let Some(label) = label {
            out.push(button(&label, &format!("location-{index}"), Page::Select(index)));
        }
    }
    out.push(button(tr!("Choose folder…"), "choose", Page::Choose));
    out
}

pub(super) fn missing_location(index: usize) -> Vec<Row> {
    vec![
        note(tr!("This file or folder is no longer available."), "missing"),
        button(tr!("Retry"), "retry", Page::Select(index)),
        button(tr!("Manage projects…"), "project", Page::Project),
    ]
}

pub(super) fn file_page(name: &str) -> Page {
    let file = Path::new(name);
    let folder = Folder { relative: file.parent().map(Path::to_path_buf).unwrap_or_default(), ..Folder::default() };
    Page::file(folder, file.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

pub(super) fn open_at(index: usize, name: &str, request: &Page) -> Page {
    let file = file_page(name);
    let page = match request {
        Page::Linked(_, line) => Page::Linked(Box::new(file), *line),
        _ => file,
    };
    Page::OpenAt(index, Box::new(page))
}

pub(super) fn confirm_switch(index: usize, file: Page, root: &str) -> Vec<Row> {
    let label = format!("{} · {}", tr!("Switch folder…"), crate::graphemes::middle(root, 52));
    vec![
        button(&label, "open-location", Page::OpenAt(index, Box::new(file))),
        button(tr!("Manage projects…"), "project", Page::Project),
    ]
}

pub(super) fn unavailable(retry: Page) -> Vec<Row> {
    let mut out = vec![
        note(tr!("This file or folder is no longer available."), "missing"),
        button(tr!("Retry"), "retry", retry.clone()),
    ];
    if let Page::Browse(folder) = retry.origin()
        && !folder.query.is_empty()
    {
        out.push(button(tr!("All files"), "clear", Page::Browse(Folder { query: String::new(), offset: 0, ..folder.clone() })));
    }
    // Keep an exact retry even when several levels disappeared. Back
    // walks up within this scope or returns to the same sealed result.
    let back = match retry.origin() {
        Page::File { folder, .. } => Some(Page::Browse(folder.clone())),
        Page::Browse(folder) | Page::Filter(folder) => folder.relative.parent().map(|parent| {
            Page::Browse(Folder { relative: parent.to_owned(), ..Folder::default() })
        }),
        Page::Result(offset, id, key, Some(_), _) => Some(Page::Result(*offset, id.clone(), key.clone(), None, 0)),
        Page::Result(offset, ..) => Some(Page::Changes(*offset)),
        _ => None,
    };
    if let Some(page) = back { out.push(button(tr!("Back"), "back", page)); }
    out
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
    if !folder.query.is_empty() {
        out.push(button(tr!("All files"), "clear", Page::Browse(Folder { query: String::new(), offset: 0, ..folder.clone() })));
    }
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
            out.push(button(&short, &format!("file-{index}"), Page::file(folder.clone(), name)));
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
    let mut out = Vec::new();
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

pub(super) fn preview(name: &str, content: Preview, start: usize, back: Page, same_project: bool, page: impl Fn(usize) -> Page) -> Vec<Row> {
    let mut out = vec![
        button(tr!("Back"), "back", back),
        note(&crate::graphemes::middle(name, 52), "inspect"),
    ];
    match content {
        Preview::Large => out.push(note(tr!("This file is too large to preview."), "large")),
        Preview::Binary => out.push(note(tr!("Text preview is unavailable for this file."), "binary")),
        Preview::Text(words) if words.is_empty() => out.push(note(tr!("Empty file"), "empty")),
        Preview::Text(words) => {
            let Some(lines) = wrapped(&words, None) else {
                out.push(note(tr!("Text preview is unavailable for this file."), "binary"));
                return out;
            };
            if same_project && !words.trim().is_empty() {
                let draft = Page::Draft(Box::new(page(start)), std::sync::Arc::from(words.as_str()));
                out.push(button(tr!("Edit a copy in this Thread"), "draft", draft));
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
    fn switching_files_keeps_one_shallow_copy_of_the_browsed_page() {
        let folder = Folder { query: "draft".into(), offset: PAGE, ..Folder::default() };
        let rows = vec![
            button("one", "file-0", Page::file(folder.clone(), "one".into())),
            button("two", "file-1", Page::file(folder.clone(), "two".into())),
        ];
        let mut current = Page::Browse(folder);
        for key in ["file-0", "file-1", "file-0"] {
            let mut action = pick(rows.clone(), key);
            action.keep_listing(Some(&current), if matches!(current, Page::Browse(_)) { &rows } else { &[] });
            let Page::File { folder, siblings, .. } = &action else { panic!() };
            assert_eq!((folder.query.as_str(), folder.offset), ("draft", PAGE));
            assert_eq!(siblings.len(), rows.len());
            assert!(siblings.iter().all(|row| matches!(&row.2, Some(Page::File { siblings, .. }) if siblings.is_empty())));
            current = action;
        }
        assert!(matches!(file_page("one"), Page::File { siblings, .. } if siblings.is_empty()));
    }

    #[test]
    fn attached_link_keeps_its_grant_and_line_through_recovery() {
        let temp = std::env::temp_dir().join(format!("files-attached-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let current = base.join("local");
        let attached = base.join("remote-name");
        let outsider = base.join("separate");
        let nested = attached.join("chapter");
        let file = nested.join("report.txt");
        for root in [&current, &attached, &outsider] {
            std::fs::create_dir_all(root.join("chapter")).unwrap();
            std::fs::write(root.join("chapter/report.txt"), root.file_name().unwrap().to_str().unwrap()).unwrap();
        }
        let roots = [current.as_path(), attached.as_path()];
        let denied = outsider.join("chapter/report.txt");
        for target in [&denied, &current.join("chapter/report.txt"), &attached.join("../separate/chapter/report.txt")] {
            assert!(reference::attached(target, 0, roots.into_iter()).is_none());
        }
        assert!(reference::attached(&file, 0, [current.as_path()].into_iter()).is_none());
        assert!(reference::attached(&file, 0, roots.into_iter().chain([nested.as_path()])).is_none());
        let request = Page::Linked(Box::new(Page::Handoff(file.clone())), 17);
        let (index, name) = reference::attached(&file, 0, roots.into_iter()).unwrap();
        let Page::OpenAt(index, file_page) = open_at(index, name, &request) else { panic!() };
        let menu = confirm_switch(index, *file_page, roots[index].to_str().unwrap());
        let Page::OpenAt(at, page) = pick(menu, "open-location") else { panic!() };
        let dir = path::Directory::project(roots[at]).unwrap();
        let mut action = *page;
        for revision in ["corrected", "reopened"] {
            let Page::Linked(inner, 17) = &action else { panic!() };
            let Page::File { folder, name: leaf, .. } = inner.as_ref() else { panic!() };
            let relative = folder.relative.join(leaf);
            assert_eq!(dir.path().join(&relative), file);
            std::fs::remove_file(&file).unwrap();
            std::fs::hard_link(&denied, &file).unwrap();
            assert!(reference::inspect(&dir, relative.to_str().unwrap()).is_none());
            std::fs::remove_file(&file).unwrap();
            assert!(reference::inspect(&dir, relative.to_str().unwrap()).is_none());
            action = pick(unavailable(action), "retry");
            std::fs::write(&file, revision).unwrap();
            assert!(matches!(reference::inspect(&dir, relative.to_str().unwrap()), Some(Preview::Text(t)) if t == revision));
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn rejected_search_can_be_corrected_without_leaving_the_folder() {
        let temp = std::env::temp_dir().join(format!("files-correction-{}", std::process::id()));
        std::fs::create_dir_all(temp.join("draft")).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let dir = path::Directory::project(&base).unwrap();
        std::fs::write(base.join("draft/proposal"), "draft").unwrap();
        let mut folder = Folder { relative: "draft".into(), ..Folder::default() };
        for query in ["a\nb".to_string(), "λ".repeat(3000)] {
            folder.query = query;
            assert!(browse(&dir, folder.clone()).is_none());
            let failed = || unavailable(Page::Browse(folder.clone()));
            assert!(matches!(pick(failed(), "retry"), Page::Browse(edit) if edit.query == folder.query));
            let Page::Browse(clear) = pick(failed(), "clear") else { panic!() };
            assert_eq!(clear.relative, folder.relative);
            assert!(matches!(pick(browse(&dir, clear).unwrap(), "file-0"), Page::File { .. }));
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn missing_link_keeps_retry_and_walks_back_inside_the_same_folder() {
        let folder = Folder { relative: PathBuf::from("drafts").join("local"), ..Folder::default() };
        let page = Page::Linked(Box::new(Page::file(folder.clone(), "entry".into())), 9);
        let Page::Linked(file, 9) = pick(unavailable(page.clone()), "retry") else { panic!() };
        assert!(matches!(*file, Page::File { folder: held, name, start: 0, .. } if held.relative == folder.relative && name == "entry"));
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
            // The folder field supplies the query directly and no menu action can replace its scope.
            let plain = browse(&root, Folder::default()).unwrap();
            assert!(plain.iter().all(|row| !matches!(row.1.as_str(), "find" | "filter" | "refresh" | "locations")));
            let mut folder = Folder { query: "draft/Δelta.txt".into(), ..Folder::default() };
            let Page::File { folder, name: file, .. } = pick(browse(&root, folder).unwrap(), "file-0") else { panic!() };
            assert_eq!(folder.query, file);
            let Preview::Text(words) = root.inspect(&file).unwrap() else { panic!() };
            assert_eq!(words, project);
            let Page::Browse(back) = pick(preview(&file, Preview::Text(words), 0, Page::Browse(folder), true, |_| Page::Retry), "back")
                else { panic!() };
            assert_eq!(back.query, file);
            let Page::Browse(clear) = pick(browse(&root, back).unwrap(), "clear") else { panic!() };
            assert!(clear.query.is_empty());
            let Page::Browse(mut child) = pick(browse(&root, clear).unwrap(), "dir-0") else { panic!() };
            child.query = "δEL".into();
            assert!(matches!(pick(browse(&root, child).unwrap(), "file-0"), Page::File { name, .. } if name == "Δelta.txt"));
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn hidden_grants_do_not_shift_the_selected_project() {
        for _ in 0..2 {
            let rows = locations([Some("own".into()), None, Some("other".into())].into_iter());
            assert!(rows.iter().all(|row| row.1 != "location-1"));
            assert!(matches!(pick(rows, "location-2"), Page::Select(2)));
            let choices = locations(std::iter::empty());
            assert_eq!(choices.len(), 1);
            assert!(matches!(pick(choices, "choose"), Page::Choose));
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
            let options = filters(&root, Folder::default()).unwrap();
            let folder = options.into_iter().find_map(|row| match row.2 {
                Some(Page::Browse(folder)) if folder.extension == "rs" => Some(folder),
                _ => None,
            }).unwrap();
            let Page::File { folder, name: file, .. } = pick(browse(&root, folder).unwrap(), "file-0") else { panic!() };
            let text = root.inspect(&file).unwrap();
            let rows = preview(&file, text, 0, Page::Browse(folder), true, |_| Page::Retry);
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
            let Page::File { folder, name, start, siblings } = action else { panic!() };
            // The panel tool reloads its current page without adding a row to the preview.
            assert!(matches!(root.inspect(&name), Some(Preview::Text(_))));
            let refresh = Page::File { folder, name: name.clone(), start, siblings };
            std::fs::remove_file(&file).unwrap();
            assert!(root.inspect(&name).is_none());
            action = pick(unavailable(refresh), "retry");
            assert!(matches!(&action, Page::File { name: target, start: 0, .. } if target == &name));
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
            // Refresh now reloads the panel page. Back still targets the same Changes page.
            assert!(matches!(pick(show(), "back"), Page::Changes(PAGE)));
            assert!(show().iter().all(|row| row.1 != "refresh"));
            std::fs::write(base.join("memo"), "saved").unwrap();
            assert!(matches!(pick(show(), &format!("result-{PAGE}")), Page::Changes(PAGE)));
            assert!(show().iter().any(|row| row.1 == format!("result-{}", PAGE + 1) && row.2.is_none()));
            std::fs::remove_file(base.join("memo")).unwrap();
            assert!(show().iter().any(|row| row.1 == format!("result-{PAGE}") && row.2.is_none()));
        }
        std::fs::remove_dir(&base).unwrap();
    }

    #[test]
    fn only_a_current_project_preview_can_seed_an_editable_copy() {
        let temp = std::env::temp_dir().join(format!("files-copy-{}", std::process::id()));
        std::fs::create_dir(&temp).unwrap();
        let base = crate::os_fs::canonical(&temp).unwrap();
        let file = base.join("review.md");
        let read = |same_project| {
            let directory = path::Directory::project(&base)?;
            let content = reference::inspect(&directory, "review.md")?;
            preview("review.md", content, PAGE, Page::Retry, same_project, |at| {
                Page::File { folder: Folder::default(), name: "review.md".into(), start: at, siblings: Vec::new() }
            }).into_iter().find_map(|row| match row.2 {
                Some(Page::Draft(_, words)) => Some(words),
                _ => None,
            })
        };
        let mut editor = String::new();
        for version in ["α\n", "β\n"] {
            let original = version.repeat(PAGE + 2);
            std::fs::write(&file, &original).unwrap();
            assert!(read(false).is_none());
            let snapshot = read(true).unwrap();
            std::fs::write(&file, format!("{original}updated")).unwrap();
            assert!(reference::reviewed(&snapshot, read(true).as_deref()).is_none());
            std::fs::remove_file(&file).unwrap();
            assert!(reference::reviewed(&snapshot, read(true).as_deref()).is_none());
            std::fs::write(&file, &original).unwrap();
            editor.push_str(reference::reviewed(&snapshot, read(true).as_deref()).unwrap());
            editor.push_str("edited");
            assert_eq!(std::fs::read_to_string(&file).unwrap(), original);
            editor.clear();
        }
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn paging_inspection_returns_to_the_same_offset() {
        let data = "row\n".repeat(90);
        for (start, action, expected) in [(0, "next", PAGE), (PAGE, "previous", 0)] {
            let lines = preview("file", Preview::Text(data.clone()), start, Page::Retry, true, Page::Changes);
            assert!(matches!(pick(lines, action), Page::Changes(at) if at == expected));
        }
    }
}
