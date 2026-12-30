use super::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum SearchScope {
    Computer,
    Home,
    Current,
}
impl SearchScope {
    pub const ALL: [Self; 3] = [Self::Computer, Self::Home, Self::Current];
}

pub struct SearchView {
    pub worker: crate::search::Search,
    pub owner: PathOwner,
    pub request: u64,
    pub generation: u64,
    pub scope: SearchScope,
    pub root: PathBuf,
    pub query: String,
    pub selected: usize,
    pub offset: usize,
    pub page: usize,
}
impl App {
    pub fn recursive_editing(&self) -> bool {
        matches!(
            self.dialog,
            Some(Dialog::Edit {
                kind: EditKind::RecursiveSearch,
                ..
            })
        )
    }
    pub fn begin_recursive_search(&mut self) {
        if self.in_trash() || self.in_archive() || self.busy {
            return;
        }
        let query = match &self.dialog {
            Some(Dialog::Edit { text, .. }) => text.clone(),
            _ => self.tab().filter.clone(),
        };
        self.open_search(SearchScope::Current, query);
    }

    fn search_root(&self, scope: SearchScope) -> PathBuf {
        match scope {
            SearchScope::Computer => PathBuf::from("/"),
            SearchScope::Home => self.home().to_owned(),
            SearchScope::Current => self.tab().cwd.clone(),
        }
    }

    pub(super) fn open_search(&mut self, scope: SearchScope, query: String) {
        self.cancel_dialog();
        self.search = Some(SearchView {
            worker: Default::default(),
            owner: PathOwner::current(self, self.active),
            request: self.tab().request,
            generation: self.token(),
            scope,
            root: self.search_root(scope),
            query: String::new(),
            selected: 0,
            offset: 0,
            page: 1,
        });
        self.begin_edit(EditKind::RecursiveSearch, query.clone(), 0..query.len());
        self.hits.clear();
        self.update_recursive_search();
    }
    pub(super) fn set_search_scope(&mut self, generation: u64, scope: SearchScope) {
        if self
            .search
            .as_ref()
            .is_none_or(|v| v.generation != generation || v.scope == scope)
            || (scope == SearchScope::Current && !self.filter_deep_allowed(self.active))
        {
            return;
        }
        let root = self.search_root(scope);
        if let Some(view) = &mut self.search {
            view.root = root;
            view.scope = scope;
        }
        self.restart_search();
    }
    pub(super) fn update_recursive_search(&mut self) {
        let Some(Dialog::Edit {
            kind: EditKind::RecursiveSearch,
            text,
            ..
        }) = &self.dialog
        else {
            return;
        };
        if self.search.as_ref().is_some_and(|view| view.query != *text) {
            self.restart_search();
        }
    }
    pub(super) fn restart_search(&mut self) {
        let generation = self.token();
        let (
            Some(view),
            Some(Dialog::Edit {
                kind: EditKind::RecursiveSearch,
                text,
                ..
            }),
        ) = (&mut self.search, &self.dialog)
        else {
            return;
        };
        view.generation = generation;
        view.query.clone_from(text);
        view.selected = 0;
        view.offset = 0;
        view.worker
            .start(view.root.clone(), view.query.clone(), self.settings.hidden);
        self.hits.clear();
    }
    pub(super) fn poll_search(&mut self) {
        if let Some(view) = &self.search
            && (!self.recursive_editing()
                || !view.owner.valid(self)
                || view.owner.pane != self.active
                || view.request != self.tab().request)
        {
            self.cancel_dialog();
        }
        if let Some(view) = &mut self.search {
            view.worker.poll();
        }
    }
    pub(super) fn search_move(&mut self, delta: isize) {
        if let Some(view) = &mut self.search {
            view.selected = view
                .selected
                .saturating_add_signed(delta)
                .min(view.worker.results.total.saturating_sub(1));
        }
    }
    pub(super) fn search_open(&mut self, index: usize) {
        let Some(view) = &self.search else {
            return;
        };
        if !view.owner.valid(self)
            || view.owner.pane != self.active
            || view.request != self.tab().request
        {
            self.cancel_dialog();
            return;
        }
        let Some(path) = view.worker.results.path(index).cloned() else {
            return;
        };
        self.cancel_dialog();
        self.reveal_path(&path, false);
    }
}
