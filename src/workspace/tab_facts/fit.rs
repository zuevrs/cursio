//! How the facts under the name of a row of the tab's card give way when they do not fit (design62_blocks_cards_look, his A949e, the third rule of a block): never cut in the middle of a fact.
//! The line under a name said `~/Documents/Qoder · GLM-5.3-Flash Unconso… · …`: the box cut it at its end, in the middle of the model, which is the fact that was wanted. Here the PATH
//! gives way, from its left (its first components, then its letters), and the model is kept whole; when the path cannot give more, the level of the model goes, then the path itself,
//! and only a model that is longer than the room is left to the box. The room is the caller's, who measures the text as it is drawn (`fits`), so that a wide letter or a narrow one is
//! counted for what it takes.

use crate::graphemes;

/// What stands between two facts of a line.
const SEP: &str = " \u{b7} ";
/// What stands where the left of a path was taken out.
const ELLIPSIS: char = '\u{2026}';
/// The fewest letters of a path's last component that are kept when its letters are cut from the left (with the ellipsis, a path of seven signs says which folder it is).
const LEAST: usize = 6;

/// Where a program is and what it runs on, as the line under its name has them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Place {
    pub folder: Option<String>,
    pub branch: Option<String>,
    pub how: Option<String>,
}

impl Place {
    /// The line as `agent_row::lines` joins it: the facts that are known, each trimmed, with a dot between them.
    pub(super) fn joined(&self) -> String {
        [self.folder.as_deref(), self.branch.as_deref(), self.how.as_deref()]
            .into_iter()
            .flatten()
            .map(str::trim)
            .filter(|piece| !piece.is_empty())
            .collect::<Vec<_>>()
            .join(SEP)
    }
}

/// The forms a path takes as it gives way from its left, the whole of it first: its first components go and an ellipsis stands for them (`~/Documents/Qoder` is `…/Qoder`), then the
/// letters of its last component go (`…g-project-name`), down to `LEAST` of them. Each end is whole clusters (`graphemes::tail`): a flag or a family of emoji is never torn.
fn path_forms(folder: &str) -> Vec<String> {
    let mut forms = vec![folder.to_string()];
    // The names of a path are parted by a `/`, and on Windows by a `\` as well (a folder that is not under the home folder is told with them, and with a drive).
    let separators = crate::os_paths::separators();
    let parts: Vec<&str> = folder.trim_end_matches(separators).split(separators).collect();
    // The root of a path (`~`, a drive, or the empty piece before a leading slash) says nothing a component does: the first piece that goes is the one after it.
    let drive = cfg!(windows) && parts[0].len() == 2 && parts[0].ends_with(':');
    let first = if parts.len() > 1 && (parts[0] == "~" || parts[0].is_empty() || drive) { 2 } else { 1 };
    for skip in first..parts.len() {
        forms.push(format!("{ELLIPSIS}/{}", parts[skip..].join("/")));
    }
    let last = parts.last().copied().unwrap_or_default();
    for most in (LEAST..last.chars().count()).rev() {
        let form = format!("{ELLIPSIS}{}", graphemes::tail(last, most));
        if forms.last() != Some(&form) {
            forms.push(form);
        }
    }
    forms
}

/// `place` as it stands in the room that `fits` measures: whole where it fits; else the path from its left, with the level of the model kept and then without it; else no path, with the
/// level and then without it; else the model alone, which the box cuts at its end if even that is longer than the room.
pub(super) fn fit(place: Place, fits: impl Fn(&str) -> bool) -> Place {
    if fits(&place.joined()) {
        return place;
    }
    // `how` is `model · level`: the model is the fact that is wanted, the level is the first to go once the path has given all it can.
    let mut hows = vec![place.how.clone()];
    if let Some((model, _)) = place.how.as_deref().and_then(|how| how.split_once(SEP)) {
        hows.push(Some(model.to_string()));
    }
    if let Some(forms) = place.folder.as_deref().map(path_forms) {
        for how in &hows {
            for folder in &forms {
                let tried = Place { folder: Some(folder.clone()), branch: place.branch.clone(), how: how.clone() };
                if fits(&tried.joined()) {
                    return tried;
                }
            }
        }
    }
    for how in &hows {
        let tried = Place { folder: None, branch: place.branch.clone(), how: how.clone() };
        if fits(&tried.joined()) {
            return tried;
        }
    }
    Place { folder: None, branch: None, how: hows.pop().flatten() }
}

/// How wide `text` is on one line at `size` points in the window's own text, set as the card sets it (`medium` for the weight of a loud word): what a box that cuts its text at its end is
/// measured against.
pub(super) fn measure(window: &gpui_kit::Window, text: &str, size: f32, medium: bool) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let mut run = window.text_style().to_run(text.len());
    if medium {
        run.font.weight = gpui_kit::FontWeight::MEDIUM;
    }
    let line = window.text_system().shape_line(gpui_kit::SharedString::from(text.to_string()), crate::scale::px(size), &[run], None);
    crate::scale::design(f32::from(line.width))
}
