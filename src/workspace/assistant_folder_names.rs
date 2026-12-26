//! What the lists of the window call the folder of its own of an assistant (`Store::home_of`). The folder is made once, with the name the assistant had then as its last part, and a rename leaves it where it
//! is (an agent keeps its conversations by the place of the folder), so what the disk says is a name that nobody gave the assistant now: a list that read it said `Mira` for the assistant that is called
//! `Robin`, and two folders can say one name. The id in the path says whose folder it is (`assistants::store::owner_of_home`) and the file says what that assistant is called now, so every list that names
//! a folder asks here. Nothing on the disk is renamed, and no name that a person gave a Project, no right and no id is touched.

use super::*;

impl Workspace {
    /// Keep a full path when two choices have the same visible name.
    pub(super) fn assistant_folder_choice(&self, one: &crate::assistants::record::Assistant, root: &str) -> String {
        let label = self.folder_label(Path::new(root));
        if one.allowed.iter().any(|other| other.root != root && self.folder_label(Path::new(&other.root)) == label) {
            root.to_owned()
        } else {
            label
        }
    }


    /// What the assistant whose folder of its own is `folder` is called now. None for any other folder, in a window of another Computer (it has none of this one's assistants), and where the file holds no
    /// assistant of that id (it was let go, or put away and then let go): the list says what the folder is called on the disk then, as it did.
    pub(super) fn home_name_of(&self, folder: &Path) -> Option<String> {
        if self.machine.is_some() || !folder.to_str().is_some_and(crate::assistants::store::is_home) {
            return None;
        }
        self.assistants_seen().snapshot.home_name(folder).map(str::to_string)
    }

    /// What a list calls `folder`: the name that was given to it (`Config::project_label`, a Project's own words, which nothing here changes), else the name of the assistant whose folder of its own it is
    /// (`home_name_of`), else what it is called as a folder (`project_label` again).
    pub(super) fn folder_label(&self, folder: &Path) -> String {
        // A row is drawn at every frame: a folder that is no one's own is settled by its path alone, before the file's table is asked.
        if let Some(name) = self.home_name_of(folder) {
            let given = self.config.project_about(folder);
            if given.name.is_none() {
                return match given.logo {
                    Some(logo) => format!("{logo} {name}"),
                    None => name,
                };
            }
        }
        self.config.project_label(folder)
    }

    /// The word that a tab says of the folder it is in, where the strip and the list tell two tabs of one title apart (`tab_label_plain`): the last part of the folder (`Terminal::folder`), and for the
    /// folder that Cursio made for one assistant alone what that assistant is called now, in the place of the name the folder was made with.
    pub(super) fn folder_word_of(&self, terminal: &crate::terminal::Terminal) -> Option<String> {
        terminal.cwd.as_deref().and_then(|cwd| self.home_name_of(cwd)).or_else(|| terminal.folder())
    }

    /// What a pane is called when it has no title of its own and runs no program that has a name, so that it is called by its folder (`Terminal::heading`): the folder's last part for any folder, and for
    /// the folder that Cursio made for one assistant alone what that assistant is called now. Any other heading is as the pane says it.
    pub(super) fn heading_of(&self, terminal: &crate::terminal::Terminal) -> String {
        let heading = terminal.heading();
        match self.folder_word_of(terminal) {
            Some(word) if terminal.folder().as_deref() == Some(heading.as_str()) => word,
            _ => heading,
        }
    }

    /// What a card of the agents calls the folder that a grant keeps as text (`folder`): the name the assistant has now for the folder that Cursio made for it alone, else the last part of the
    /// path, as the card always said it. None where the path has no last part.
    pub(super) fn folder_leaf_named(&self, folder: &str) -> Option<String> {
        let path = Path::new(folder);
        self.home_name_of(path).or_else(|| path.file_name().map(|name| name.to_string_lossy().into_owned()).filter(|name| !name.is_empty()))
    }

    /// The assistants, archived ones too, each by its id with the name it has now: what the one search is given besides the names of the Projects, so that a Thread found in a folder of its own is called by the
    /// assistant's name and not by the leaf of the folder (`Sources::project_name`). Nothing in a window of another Computer.
    pub(super) fn home_names(&self) -> Arc<Vec<(String, String)>> {
        if self.machine.is_some() {
            return Arc::default();
        }
        Arc::new(self.assistants_seen().snapshot.all().iter().map(|one| (one.id.as_str().to_string(), one.name.clone())).collect())
    }
}
