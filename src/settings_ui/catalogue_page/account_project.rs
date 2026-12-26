//! One account for a project, on the Agents page (`accounts::use_for_project_in`; the key is `products.<agent>.projects` in `accounts.json`, where the accounts are, and not a key of
//! `config.toml`): under the switch of the rotation of an agent that has two accounts or more, a project and the account that it works on. A project that has an account of its own has
//! the agent start on that account in its folders, and the sessions of those folders are looked for there; every other folder, and every project that is given none, works on the one in
//! use, as it did. The row is the last of the account block, so nothing above it moves, and it is there only where the window lists a project and the agent has an account to give it.

use super::account_row::Said;
use crate::settings_ui::accounts_page::access::project_choice;
use super::*;
use crate::accounts;
use crate::sessions::Product;
use std::path::PathBuf;

/// What the row is for, on the tip of the line that says which account each works on.
const PROJECT_ABOUT: &str = tr_const!("A project can work on an account of its own, and stays on it at a limit. Every other folder works on the one in use.");
/// The choice that gives the project no account of its own: short, because a chip is 160 points at the most and holds the word it shows.
pub(in crate::settings_ui) const SAME_ACCOUNT: &str = tr_const!("The one in use");
/// What the agent is on where no account is in use.
const OWN_LOGIN: &str = tr_const!("the login the agent has by itself");

/// The names of the two choices of the row of `product` (`controls::select` takes a name that lives as long as the program): the project, and the account that it works on. The five agents
/// that have accounts have one each, so that two panels that are open at once do not share a choice.
pub(in crate::settings_ui) fn selects_of(product: Product) -> (&'static str, &'static str) {
    match product {
        Product::Claude => ("agent-account-project-claude", "agent-account-for-claude"),
        Product::Codex => ("agent-account-project-codex", "agent-account-for-codex"),
        Product::Cursor => ("agent-account-project-cursor", "agent-account-for-cursor"),
        Product::OpenCode => ("agent-account-project-opencode", "agent-account-for-opencode"),
        _ => ("agent-account-project-omp", "agent-account-for-omp"),
    }
}

impl SettingsView {
    /// The projects of the row of `product`: those that the window lists (less those taken out of its list), and those that already have an account of their own there, so that none of them
    /// is out of the row's reach.
    fn account_projects(&self, product: Product) -> Vec<PathBuf> {
        let mut projects = self.yours_listed();
        for (folder, _) in accounts::projects_in(&self.catalogue.accounts.base, product) {
            if !projects.iter().any(|root| crate::os_fs::same_place(root, &folder)) {
                projects.push(folder);
            }
        }
        projects
    }

    /// The project that the row of `product` is about: the one that was chosen in it while it is there, else the one that the person is in, else the first.
    fn account_project_chosen(&self, product: Product) -> Option<PathBuf> {
        let projects = self.account_projects(product);
        self.catalogue
            .accounts
            .project
            .as_ref()
            .filter(|(of, root)| *of == product && projects.contains(root))
            .map(|(_, root)| root.clone())
            .or_else(|| self.front.as_ref().map(|front| front.root.clone()).filter(|root| projects.contains(root)))
            .or_else(|| projects.first().cloned())
    }

    /// The account that the project at `root` was given for `product`, when it has one of its own.
    fn account_of_project(&self, product: Product, root: &std::path::Path) -> Option<String> {
        accounts::projects_in(&self.catalogue.accounts.base, product).into_iter().find(|(folder, _)| crate::os_fs::same_place(folder, root)).map(|(_, account)| account)
    }

    /// How the projects of the choice are called: as the window draws them, and with the folder after the name where two of them have one name.
    fn account_project_labels(&self, projects: &[PathBuf]) -> Vec<SharedString> {
        let drawn: Vec<String> = projects.iter().map(|root| self.config.project_label(root)).collect();
        let home = crate::settings_ui::roots::home();
        projects
            .iter()
            .zip(&drawn)
            .map(|(root, label)| {
                if drawn.iter().filter(|other| *other == label).count() > 1 {
                    SharedString::from(format!("{label} \u{b7} {}", crate::projects::shown(root, home.as_deref())))
                } else {
                    SharedString::from(label.clone())
                }
            })
            .collect()
    }

    /// The row: the project, the account it works on, and a line that says which account each works on. None where there is nothing to choose: the agent has fewer than two accounts, or the
    /// window lists no project.
    pub(super) fn project_account_row(&self, product: Product, cx: &mut Context<Self>) -> Option<Div> {
        let profiles = self.account_names(product);
        if profiles.is_empty() {
            return None;
        }
        let Some(chosen) = self.account_project_chosen(product) else {
            return Some(div().text_size(px(12.0)).text_color(self.theme.text_dim).child(named(div().child(tr!("Add a project to choose an account for it.")), || "agent-account-no-project".to_string())));
        };
        let (theme, slug) = (self.theme, accounts::product_slug(product));
        let (project_name, account_name) = selects_of(product);
        let projects = self.account_projects(product);
        let at = projects.iter().position(|root| *root == chosen);
        let labels = self.account_project_labels(&projects);
        let label = self.config.project_label(&chosen);
        let this = cx.entity();
        let on_project = move |at: usize, _window: &mut Window, cx: &mut gpui_kit::App| {
            if let Some(root) = projects.get(at).cloned() {
                this.update(cx, |this, cx| this.account_project_choose(product, root, cx));
            }
        };
        let project = controls::select(project_name, labels, at, theme, on_project).within(self.scroll.bounds()).stop(self.stop(project_name, cx));

        let own = self.account_of_project(product, &chosen);
        let names: Vec<String> = profiles.iter().map(|info| info.profile.clone()).collect();
        let mut options = vec![SharedString::from(tr!(SAME_ACCOUNT))];
        options.extend(names.iter().cloned().map(SharedString::from));
        let on_account_at = own.as_ref().and_then(|account| names.iter().position(|name| name == account)).map_or(0, |ix| ix + 1);
        let this = cx.entity();
        let target = chosen.clone();
        let on_account = {
            let names = names.clone();
            let expected = own.clone();
            move |at: usize, _window: &mut Window, cx: &mut gpui_kit::App| {
                this.update(cx, |this, cx| {
                    let current = this.account_project_chosen(product);
                    let choice = project_choice(&target, current.as_deref(), &names, at);
                    let (Ok(account), true) = (choice, this.account_of_project(product, &target) == expected) else {
                        this.catalogue.accounts.said = Some((product, Said::Refused(tr!("Project selection changed. Choose the project again.").to_string())));
                        cx.notify();
                        return;
                    };
                    this.account_project_use(product, &target, account, cx);
                });
            }
        };
        let account = controls::select(account_name, options, Some(on_account_at), theme, on_account).within(self.scroll.bounds()).stop(self.stop(account_name, cx));

        let in_use = profiles.iter().find(|info| info.active).map_or_else(|| tr!(OWN_LOGIN).to_string(), |info| info.profile.clone());
        let line = match &own {
            Some(own) => tr_f!("{project} uses {account} even at a limit. Default for new Threads: {other}.", project = label, account = own, other = in_use),
            None => tr_f!("{project} follows the default account ({account}).", project = label, account = in_use),
        };
        // What the row is for is on the tip of its one line: the foot of the part says one thing, which project works on which account.
        let line = named(
            div()
                .id(SharedString::from(format!("agent-account-project-tip-{slug}")))
                .text_size(px(12.0))
                .line_height(px(17.0))
                .text_color(theme.text_dim)
                .tooltip(widgets::tip_of(tr!(PROJECT_ABOUT).to_string(), None, theme))
                .child(SharedString::from(line)),
            move || format!("agent-account-project-line-{slug}"),
        );
        let absent = own.is_some() && !self.yours_listed().iter().any(|root| crate::os_fs::same_place(root, &chosen));
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(controls::SM))
                .child(div().flex().flex_wrap().items_center().gap_x(px(controls::SM)).gap_y(px(controls::SM)).child(project).child(account))
                .child(line)
                .children(absent.then(|| named(div().text_size(px(12.0)).text_color(theme.text_dim).child(tr!("Project no longer listed. Select “The one in use” to clear this assignment.")), move || format!("accounts-unlisted-{slug}")))),
        )
    }

    /// A choice of another project in the row of `product`: the row is about it, and shows the account that it works on.
    fn account_project_choose(&mut self, product: Product, root: PathBuf, cx: &mut Context<Self>) {
        self.catalogue.accounts.project = Some((product, root));
        self.catalogue.accounts.said = None;
        cx.notify();
    }

    /// A choice of an account for the project of the row (`None`: the one in use, as every project works until it is given one). What cannot be written is said under the row, and nothing changes.
    fn account_project_use(&mut self, product: Product, root: &std::path::Path, account: Option<&str>, cx: &mut Context<Self>) {
        let wrote = accounts::use_for_project_in(&self.catalogue.accounts.base, product, root, account);
        self.catalogue.accounts.said = wrote.err().map(|why| (product, Said::Refused(tr_f!("The account was not given to the project: {why}", why = why))));
        cx.notify();
    }

    /// What the row says, for the scripts and for the tests: the project that it is about with the account that it works on, and every project of the agent that works on an account of its own.
    pub(super) fn project_accounts_describe(&self, product: Product) -> String {
        let (slug, base) = (accounts::product_slug(product), &self.catalogue.accounts.base);
        let mut out = String::new();
        if !self.account_names(product).is_empty()
            && let Some(chosen) = self.account_project_chosen(product)
        {
            let own = self.account_of_project(product, &chosen);
            out.push_str(&format!("  accounts {slug}: project row is about {} and works on {}\n", chosen.display(), own.as_deref().unwrap_or("the one in use")));
        }
        for (folder, account) in accounts::projects_in(base, product) {
            out.push_str(&format!("  accounts {slug}: project {} works on {account}\n", folder.display()));
        }
        out
    }
}
