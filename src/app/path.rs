use super::*;
use crate::{
    clipboard::{Destination, TextCopy},
    input::{Key, KeyPress},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PathOwner {
    pub pane: usize,
    pub tab: usize,
    pub cwd: PathBuf,
}
impl PathOwner {
    pub fn current(app: &App, pane: usize) -> Self {
        Self {
            pane,
            tab: app.panes[pane].active,
            cwd: app.panes[pane].tab().cwd.clone(),
        }
    }
    pub fn valid(&self, app: &App) -> bool {
        app.panes.get(self.pane).is_some_and(|p| {
            p.active == self.tab && p.tabs.get(self.tab).is_some_and(|t| t.cwd == self.cwd)
        })
    }
}
pub struct PathMenu {
    pub owner: PathOwner,
    pub anchor: Position,
    pub parents: Vec<PathBuf>,
    pub selected: usize,
    pub offset: usize,
    pub capacity: usize,
}
pub(super) struct AddressRequest {
    token: u64,
    owner: FilterOwner,
    revision: u64,
    cancel: crate::operations::Cancellation,
}
impl Drop for AddressRequest {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

pub(super) struct Reveal {
    request: u64,
    name: std::ffi::OsString,
    open: bool,
}
impl App {
    fn address_error(&mut self, message: String) {
        if let Some(Dialog::Edit {
            kind: EditKind::Path(_),
            error,
            ..
        }) = &mut self.dialog
        {
            *error = Some(fs::clean(&message));
        }
    }
    pub(super) fn submit_address(&mut self, original: PathBuf, text: String) {
        self.address = None;
        if self.submit_after_paste() {
            return;
        }
        if text == "trash:///" {
            self.cancel_dialog();
            self.open_trash(None);
            return;
        }
        let path = if text.starts_with("file:/") {
            match crate::clipboard::files::path(&text) {
                Ok(path) => path,
                Err(error) => {
                    self.address_error(error.to_string());
                    return;
                }
            }
        } else if text.contains("://") {
            self.cancel_dialog();
            self.connect_address(text);
            return;
        } else if text == original.to_string_lossy() {
            original
        } else if text == "~" {
            self.home().to_path_buf()
        } else if let Some(rest) = text.strip_prefix("~/") {
            self.home().join(rest)
        } else {
            self.tab().cwd.join(text)
        };
        if !self.in_trash() && self.tab().cwd == path {
            self.cancel_dialog();
            return;
        }
        let request = AddressRequest {
            token: self.token(),
            owner: FilterOwner::current(self, self.active),
            revision: self.editor.revision,
            cancel: Default::default(),
        };
        if self
            .worker
            .resolve_address(request.token, path, request.cancel.clone())
        {
            self.address = Some(request);
        } else {
            self.address_error("Не удалось проверить путь".into());
        }
    }

    pub(super) fn accept_address(&mut self, token: u64, path: PathBuf, file: Result<bool, String>) {
        if self.address.as_ref().is_none_or(|r| r.token != token) {
            return;
        }
        let request = self.address.take().unwrap();
        if !request.owner.valid(self)
            || request.owner.owner.pane != self.active
            || request.revision != self.editor.revision
            || self.editor_menu.is_some()
            || !matches!(
                self.dialog,
                Some(Dialog::Edit {
                    kind: EditKind::Path(_),
                    ..
                })
            )
        {
            return;
        }
        match file {
            Err(error) => self.address_error(error),
            Ok(is_file) => {
                self.cancel_dialog();
                self.hits.clear();
                if is_file {
                    self.reveal_path(&path, true);
                } else {
                    self.navigate(path, true);
                }
            }
        }
    }

    /// Only the explicit address command opens a viewer. Search and places reveal the entry.
    pub(super) fn reveal_path(&mut self, path: &Path, open: bool) {
        let (Some(parent), Some(name)) = (path.parent(), path.file_name()) else {
            return;
        };
        self.navigate(parent.to_owned(), true);
        self.tab_mut().reset_filter_terms();
        self.reveal = Some(Reveal {
            request: self.tab().request,
            name: name.to_owned(),
            open,
        });
    }

    pub(super) fn finish_reveal(&mut self) {
        let Some(reveal) = &self.reveal else { return };
        if reveal.request != self.tab().request || self.dialog.is_some() || self.in_trash() {
            self.reveal = None;
            return;
        }
        if self.tab().loading {
            return;
        }
        let reveal = self.reveal.take().unwrap();
        if self.tab().error.is_some() {
            return;
        }
        // The worker canonicalizes the parent. Match the raw final component, never
        // a shortened label, a lossy UTF-8 conversion, or the pre-scan selection.
        let hidden = self.settings.hidden;
        let tab = self.tab_mut();
        let path = tab.cwd.join(&reveal.name);
        // A collapsed tree projection already omits hidden nodes from entries.
        if !hidden && reveal.name.as_encoded_bytes().starts_with(b".") {
            tab.revealed.insert(path.clone());
            tab.rebuild(hidden);
        }
        let Some(index) = tab
            .visible
            .iter()
            .position(|&i| tab.entries[i].path == path)
        else {
            self.message("Файл или папка больше не найдены", true);
            return;
        };
        tab.selected = index;
        tab.follow_selection = true;
        tab.reset_range();
        if reveal.open && tab.archive.is_none() && !tab.entries[tab.visible[index]].directory {
            self.message(
                format!("Найден файл {}", reveal.name.to_string_lossy()),
                false,
            );
            self.worker.open(path);
        }
    }

    pub fn take_text_copy(&mut self) -> Option<TextCopy> {
        self.text_copy.take()
    }
    pub fn text_copy_current(&self, id: u64) -> bool {
        self.text_copy_token == id
    }
    pub fn retry_text_copy(&mut self, request: TextCopy) {
        if self.text_copy_current(request.id) {
            self.text_copy = Some(request);
        }
    }
    pub fn finish_text_copy(&mut self, id: u64, result: Result<Destination, String>) {
        if self.text_copy_token != id {
            return;
        }
        self.text_copy_token = 0;
        match result {
            Ok(Destination::System) => self.message("Текст скопирован в буфер обмена", false),
            Ok(Destination::Terminal) => {
                self.message("Текст отправлен в буфер терминала (OSC 52)", false)
            }
            Err(error) => self.message(format!("Не удалось скопировать текст: {error}"), true),
        }
    }
    pub(super) fn request_text_copy(&mut self, text: String) {
        let id = self.token();
        self.text_copy_token = id;
        self.text_copy = Some(TextCopy { id, text });
        self.message("Копирование текста…", false);
    }
    pub fn copy_path(&mut self, path: &Path) {
        if let Some(uri) = self
            .network
            .location(path)
            .and_then(|l| l.address_for(path))
        {
            self.request_text_copy(uri);
            return;
        }
        let Some(text) = path.to_str() else {
            self.text_copy_token = self.token();
            self.text_copy = None;
            self.message(
                "Путь содержит байты вне UTF-8; текстовый буфер не передаст его без искажения",
                true,
            );
            return;
        };
        self.request_text_copy(text.into());
    }
    pub(super) fn copy_path_text(&mut self) {
        if let Some(Dialog::Edit {
            kind: EditKind::Path(original),
            text,
            ..
        }) = &self.dialog
        {
            if text == &original.to_string_lossy() {
                self.copy_path(&original.clone());
            } else {
                self.request_text_copy(text.clone());
            }
        }
    }
    pub(super) fn edit_path(&mut self, owner: PathOwner) {
        if !owner.valid(self) {
            return;
        }
        self.active = owner.pane;
        let text = if self.in_trash() {
            "trash:///".into()
        } else {
            self.network
                .location(&owner.cwd)
                .and_then(|l| l.address_for(&owner.cwd))
                .unwrap_or_else(|| owner.cwd.to_string_lossy().into_owned())
        };
        let len = text.len();
        self.begin_edit(EditKind::Path(owner.cwd.clone()), text, 0..len);
    }
    pub(super) fn go_path(&mut self, owner: PathOwner, path: PathBuf) {
        if !owner.valid(self) {
            return;
        }
        self.active = owner.pane;
        if self.tab().cwd != path || self.in_trash() {
            self.navigate(path, true);
        } else {
            self.edit_path(owner);
        }
    }
    pub(super) fn path_parents(&mut self, owner: PathOwner, anchor: Position) {
        if !owner.valid(self) {
            return;
        }
        let mut parents: Vec<_> = owner
            .cwd
            .ancestors()
            .skip(1)
            .map(Path::to_path_buf)
            .collect();
        if let Some(location) = self.network.location(&owner.cwd) {
            parents.retain(|p| p.starts_with(&location.root));
        }
        parents.reverse();
        let selected = parents.len().saturating_sub(1);
        self.dialog = Some(Dialog::Paths(PathMenu {
            owner,
            anchor,
            parents,
            selected,
            offset: 0,
            capacity: 1,
        }));
    }
    pub(super) fn choose_parent(&mut self, index: usize) {
        let Some(Dialog::Paths(menu)) = self.dialog.take() else {
            return;
        };
        if let Some(path) = menu.parents.get(index) {
            self.go_path(menu.owner, path.clone());
        }
    }
    pub(super) fn copy_menu_path(&mut self) {
        let Some(Dialog::Paths(menu)) = self.dialog.take() else {
            return;
        };
        if menu.owner.valid(self) {
            self.copy_path(&menu.owner.cwd);
        }
    }
    pub(super) fn edit_menu_path(&mut self) {
        let Some(Dialog::Paths(menu)) = self.dialog.take() else {
            return;
        };
        self.edit_path(menu.owner);
    }
    pub(super) fn scroll_paths(&mut self, delta: isize) {
        if let Some(Dialog::Paths(menu)) = &mut self.dialog {
            menu.selected = menu
                .selected
                .saturating_add_signed(delta)
                .min(menu.parents.len().saturating_sub(1));
        }
    }
    pub(super) fn path_menu_key(&mut self, press: KeyPress) {
        if self.settings.action_for(press) == Some(Action::CopyPath) || press == KeyPress::ctrl('c')
        {
            self.copy_menu_path();
            return;
        }
        if self.settings.action_for(press) == Some(Action::Quit) {
            self.action(Action::Quit);
            return;
        }
        if press.ctrl || press.alt || press.shift {
            return;
        }
        let Some(Dialog::Paths(menu)) = &mut self.dialog else {
            return;
        };
        match press.key {
            Key::Escape => self.cancel_dialog(),
            Key::Enter => {
                let index = menu.selected;
                self.choose_parent(index);
            }
            Key::Up => self.scroll_paths(-1),
            Key::Down => self.scroll_paths(1),
            Key::Home => menu.selected = 0,
            Key::End => menu.selected = menu.parents.len().saturating_sub(1),
            Key::PageUp => {
                let page = menu.capacity as isize;
                self.scroll_paths(-page);
            }
            Key::PageDown => {
                let page = menu.capacity as isize;
                self.scroll_paths(page);
            }
            _ => {}
        }
    }
}
