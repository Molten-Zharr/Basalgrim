use super::*;
use crate::{
    input::{Key, KeyPress},
    preferences::TilePart,
    view::ViewMode,
};

#[derive(Clone)]
pub struct ViewMenu {
    pub token: u64,
    pub owner: PathOwner,
    pub request: u64,
    pub selected: usize,
}
impl ViewMenu {
    pub const FIRST_SIZE: usize = ViewMode::ALL.len();
    pub const RESET_SIZES: usize = Self::FIRST_SIZE + TilePart::ALL.len();

    pub(super) fn valid(&self, app: &App) -> bool {
        self.owner.valid(app) && app.panes[self.owner.pane].tab().request == self.request
    }
}
impl App {
    pub(super) fn zoom_file_pane(&mut self, pane: usize, direction: i8) {
        let zoom = self.settings.file_zoom[pane];
        let next = zoom.step(self.settings.view_mode(), direction);
        if next == zoom || self.external_drag_active() {
            return;
        }
        self.cancel_file_drag();
        self.finish_marquee(true);
        self.finish_column_drag(true);
        self.settings.file_zoom[pane] = next;
        self.invalidate_tree_hits();
        self.preferences_changed();
    }
    pub(super) fn duplicate_destination(&self) -> Option<PathBuf> {
        let sources = self.tab().targets();
        let parent = sources.first()?.parent()?;
        sources
            .iter()
            .all(|p| p.parent() == Some(parent))
            .then(|| parent.to_path_buf())
    }

    pub fn open_view_menu(&mut self) {
        if self.dialog.is_some() {
            return;
        }
        self.finish_marquee(true);
        self.dialog = Some(Dialog::View(ViewMenu {
            token: self.token(),
            owner: PathOwner::current(self, self.active),
            request: self.panes[self.active].tab().request,
            selected: ViewMode::ALL
                .iter()
                .position(|v| *v == self.settings.view_mode())
                .unwrap(),
        }));
    }
    pub fn view_control(&mut self, token: u64, mode: Option<ViewMode>, delta: isize) {
        let Some(Dialog::View(menu)) = &self.dialog else {
            return;
        };
        if menu.token != token || !menu.valid(self) {
            return;
        }
        if let Some(mode) = mode {
            self.dialog = None;
            self.select_view(mode);
        } else {
            self.settings.view_columns = self
                .settings
                .view_columns
                .saturating_add_signed(delta as i8)
                .clamp(1, 16);
            self.preferences_changed();
        }
    }
    pub(super) fn view_tile_size(&mut self, token: u64, part: Option<TilePart>, delta: isize) {
        if self.settings.view_mode() != ViewMode::Icons
            || !matches!(&self.dialog, Some(Dialog::View(menu)) if menu.token == token && menu.valid(self))
        {
            return;
        }
        let Some(Dialog::View(menu)) = &mut self.dialog else {
            return;
        };
        if let Some(part) = part {
            menu.selected =
                ViewMenu::FIRST_SIZE + TilePart::ALL.iter().position(|p| *p == part).unwrap();
            if delta == 0 {
                let origin = menu.clone();
                self.edit_tile_size(part, Some(origin));
                return;
            }
            part.adjust(&mut self.settings.appearance, delta);
        } else {
            menu.selected = ViewMenu::RESET_SIZES;
            self.settings.appearance.tile_sizes = Default::default();
        }
        self.preferences_changed();
    }
    pub fn select_view(&mut self, mode: ViewMode) {
        self.cancel_file_drag();
        self.finish_marquee(true);
        self.settings.view = Some(mode);
        self.settings.grid = mode == ViewMode::Icons;
        let hidden = self.settings.hidden;
        for tab in self.panes.iter_mut().flat_map(|p| &mut p.tabs) {
            tab.enable_tree(mode == ViewMode::Tree, hidden);
            tab.group_view = None;
            tab.offset = 0;
            tab.follow_selection = true;
            tab.column_rows = 0;
        }
        if let Some(trash) = &mut self.trash {
            trash.files.group_view = None;
            trash.files.offset = 0;
            trash.files.column_rows = 0;
            trash.files.follow_selection = true;
        }
        self.hits.clear();
        self.drop_regions.clear();
        self.preferences_changed();
        self.update_preview();
    }
    pub(super) fn view_key(&mut self, press: KeyPress) -> bool {
        let Some(Dialog::View(menu)) = &mut self.dialog else {
            return false;
        };
        let token = menu.token;
        let last = if self.settings.view_mode() == ViewMode::Icons {
            ViewMenu::RESET_SIZES
        } else {
            ViewMode::ALL.len() - 1
        };
        let selected = menu.selected.min(last);
        match press.key {
            Key::Escape => self.cancel_dialog(),
            Key::Home => menu.selected = 0,
            Key::End => menu.selected = last,
            Key::Up => menu.selected = selected.saturating_sub(1),
            Key::Down => menu.selected = (selected + 1).min(last),
            Key::Left | Key::Right | Key::Enter if selected >= ViewMenu::FIRST_SIZE => {
                let part = TilePart::ALL.get(selected - ViewMenu::FIRST_SIZE).copied();
                let delta = match press.key {
                    Key::Left => -1,
                    Key::Right => 1,
                    _ => 0,
                };
                if part.is_some() || delta == 0 {
                    self.view_tile_size(token, part, delta);
                }
            }
            Key::Left => self.view_control(token, None, -1),
            Key::Right => self.view_control(token, None, 1),
            Key::Enter => {
                let mode = ViewMode::ALL[selected];
                self.view_control(token, Some(mode), 0);
            }
            _ => {}
        }
        true
    }
    pub fn scroll_file_columns(&mut self, owner: &PathOwner, request: u64, delta: isize) {
        if self.dialog.is_none()
            && owner.valid(self)
            && self.panes[owner.pane].tab().request == request
            && self.settings.view_mode() == ViewMode::Columns
        {
            self.file_tab_mut(owner.pane).scroll_rows(delta);
        }
    }
}
