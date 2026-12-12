//! Dropping folders from Finder onto the tab strip (`bar.rs`) or the vertical tab list (`sidebar.rs`).
//!
//! Each dropped folder opens a new tab in that folder (`Workspace::open_tab`), up to [`MOST_DROPPED_TABS`] at once so an accidental drop
//! of dozens of folders cannot flood the window. A drop with no folder shows a calm one-line note (`Only folders open as tabs`) and the
//! strip lights on hover only when the carried paths include a folder; a drop on a pane itself is still handled by
//! `TerminalView::drop_paths`.

use super::*;
use crate::design::{self, Tone};

/// How many folders a single drop on the tab strip opens as tabs before leaving the rest out with a note.
pub(super) const MOST_DROPPED_TABS: usize = 8;

/// Calm note shown when external paths dropped on the tab strip or vertical tab list include no folder.
pub(super) const ONLY_FOLDERS_NOTE: &str = tr_const!("Only folders open as tabs");

#[cfg(test)]
static LAST_STRIP_DRAG_LIT: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

#[cfg(test)]
pub(super) fn take_last_strip_drag_lit() -> Option<bool> {
    match LAST_STRIP_DRAG_LIT.swap(0, std::sync::atomic::Ordering::SeqCst) {
        1 => Some(false),
        2 => Some(true),
        _ => None,
    }
}

/// Whether dragging `paths` over the tab strip or vertical tab list should light the strip as a drop target: only when at least one carried
/// path is a folder.
///
/// It is asked at each frame of the drag, so the disk is asked once for the paths together, on a thread of its own and waited for a blink (`stuck_disk`): a path on a mount that does not answer is not known to
/// be a folder, and the strip stays dark for it.
pub(super) fn strip_lights_for_drop(paths: &[PathBuf]) -> bool {
    let lit = crate::stuck_disk::dirs_among("drop", paths).is_some_and(|folders| folders.contains(&true));
    #[cfg(test)]
    LAST_STRIP_DRAG_LIT.store(if lit { 2 } else { 1 }, std::sync::atomic::Ordering::SeqCst);
    lit
}

/// The look of a tab, a row of the list or the plus while what it would take is carried over it (`t2`, b243: one look for the three): a wash of
/// the accent and a ring just inside the edge. A place that would do nothing with what is carried is not given it.
pub(super) fn lit_for_carried(style: gpui_kit::StyleRefinement, theme: &Theme) -> gpui_kit::StyleRefinement {
    let (wash, ring) = design::drop_place(theme);
    style.bg(wash).shadow(vec![ring])
}

/// Styles a tab-strip or sidebar drop target during an `ExternalPaths` drag: lights the target only when a folder is carried.
pub(super) fn style_strip_drop(style: gpui_kit::StyleRefinement, dropped: &ExternalPaths, theme: &Theme) -> gpui_kit::StyleRefinement {
    if strip_lights_for_drop(dropped.paths()) {
        style.bg(design::selected(theme, Tone::Ground))
    } else {
        style
    }
}

/// True in a scripted offscreen run when `CURSIO_FAKE_STRIP_DRAG` is set, so the tab strip can be pictured with its folder-drop highlight.
pub(super) fn script_drag_over_strip() -> bool {
    #[cfg(feature = "offscreen")]
    if std::env::var_os("CURSIO_FAKE_STRIP_DRAG").is_some() {
        return true;
    }
    false
}

/// What a drop of external paths on the tab strip turns into: the folders that open as tabs and, when more were dropped than the cap
/// allows or no folder was dropped at all, the note to show on the focused pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DroppedTabs {
    pub folders: Vec<PathBuf>,
    pub note: Option<String>,
}

/// Filters `paths` down to existing directories (following symlinks to directories), capped at [`MOST_DROPPED_TABS`].
pub(super) fn folders_for_tabs(paths: &[PathBuf]) -> DroppedTabs {
    let all: Vec<PathBuf> = paths.iter().filter(|path| super::project_follow::folder_asked(path) == Some(true)).cloned().collect();
    let total = all.len();
    let folders: Vec<PathBuf> = all.into_iter().take(MOST_DROPPED_TABS).collect();
    let extra = total.saturating_sub(MOST_DROPPED_TABS);
    let note = if folders.is_empty() && !paths.is_empty() {
        Some(tr!(ONLY_FOLDERS_NOTE).to_string())
    } else if extra > 0 {
        Some(tr_n!(
            extra,
            "Opened the first {MOST_DROPPED_TABS} folders as tabs; {n} more was left out",
            "Opened the first {MOST_DROPPED_TABS} folders as tabs; {n} more were left out",
            MOST_DROPPED_TABS = MOST_DROPPED_TABS
        ))
    } else {
        None
    };
    DroppedTabs { folders, note }
}

impl Workspace {
    /// Opens a tab in each folder carried onto the tab strip or sidebar, up to [`MOST_DROPPED_TABS`].
    pub(super) fn drop_paths_on_strip(&mut self, paths: &[PathBuf], window: &mut Window, cx: &mut Context<Self>) {
        let dropped = folders_for_tabs(paths);
        for folder in dropped.folders {
            self.open_tab(Some(folder), None, window, cx);
        }
        if let Some(note) = dropped.note {
            self.say_here(note, false, cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folders_dropped_on_the_strip_become_tabs_up_to_eight_while_files_and_missing_paths_are_ignored() {
        let root = std::env::temp_dir().join(format!("cursio-tab-drop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("temp root");

        let mut dirs = Vec::new();
        for idx in 0..10 {
            let dir = root.join(format!("dir-{idx}"));
            std::fs::create_dir_all(&dir).expect("mkdir");
            dirs.push(dir);
        }
        let file = root.join("readme.md");
        std::fs::write(&file, "hello").expect("write file");
        let missing = root.join("gone-folder");
        #[cfg(unix)]
        let linked_dir = root.join("linked-dir");
        #[cfg(unix)]
        let linked_file = root.join("linked-file");
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&dirs[0], &linked_dir).expect("symlink dir");
            std::os::unix::fs::symlink(&file, &linked_file).expect("symlink file");
        }

        struct Case {
            name: &'static str,
            input: Vec<PathBuf>,
            expected_folders: Vec<PathBuf>,
            expected_note: Option<&'static str>,
        }

        let cases = vec![
            Case {
                name: "one folder",
                input: vec![dirs[0].clone()],
                expected_folders: vec![dirs[0].clone()],
                expected_note: None,
            },
            Case {
                name: "one file shows calm note and opens no tab",
                input: vec![file.clone()],
                expected_folders: Vec::new(),
                expected_note: Some(ONLY_FOLDERS_NOTE),
            },
            Case {
                name: "a path that is gone alone shows calm note and opens no tab",
                input: vec![missing.clone()],
                expected_folders: Vec::new(),
                expected_note: Some(ONLY_FOLDERS_NOTE),
            },
            Case {
                name: "mix of folders and files keeps only folders in order",
                input: vec![file.clone(), dirs[1].clone(), dirs[2].clone()],
                expected_folders: vec![dirs[1].clone(), dirs[2].clone()],
                expected_note: None,
            },
            #[cfg(unix)]
            Case {
                name: "symlink to a folder is accepted while symlink to a file is ignored",
                input: vec![linked_dir.clone(), linked_file.clone()],
                expected_folders: vec![linked_dir.clone()],
                expected_note: None,
            },
            Case {
                name: "a path that is gone is ignored",
                input: vec![missing.clone(), dirs[3].clone()],
                expected_folders: vec![dirs[3].clone()],
                expected_note: None,
            },
            Case {
                name: "nine folders open the first eight and say one more was left out",
                input: dirs[..9].to_vec(),
                expected_folders: dirs[..8].to_vec(),
                expected_note: Some("Opened the first 8 folders as tabs; 1 more was left out"),
            },
            Case {
                name: "ten folders open the first eight and say two more were left out",
                input: dirs.clone(),
                expected_folders: dirs[..8].to_vec(),
                expected_note: Some("Opened the first 8 folders as tabs; 2 more were left out"),
            },
        ];

        for case in cases {
            let got = folders_for_tabs(&case.input);
            assert_eq!(got.folders, case.expected_folders, "case: {}", case.name);
            assert_eq!(got.note.as_deref(), case.expected_note, "case note: {}", case.name);
            assert_eq!(strip_lights_for_drop(&case.input), !case.expected_folders.is_empty(), "case light: {}", case.name);
        }

        let _ = std::fs::remove_dir_all(&root);
    }
}
