use super::*;
use crate::{
    input::{self, Key, KeyPress},
    preferences::{
        self, Appearance, BorderWeight, Corners, FontFace, IconMode, MAX_FONT_SIZE, MIN_FONT_SIZE,
        PanelMode, Theme, TilePart,
    },
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsSection {
    #[default]
    Themes,
    Shortcuts,
    Session,
    Desktop,
    Panels,
    Profiles,
    Navigation,
}
impl SettingsSection {
    pub const ALL: [Self; 7] = [
        Self::Themes,
        Self::Shortcuts,
        Self::Session,
        Self::Desktop,
        Self::Panels,
        Self::Profiles,
        Self::Navigation,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::Themes => "Темы",
            Self::Shortcuts => "Клавиши",
            Self::Navigation => "Навигация",
            Self::Session => "Сессия",
            Self::Desktop => "Система",
            Self::Panels => "Панели",
            Self::Profiles => "Свои темы",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsTab {
    #[default]
    Presets,
    Palette,
    Typography,
    Icons,
}
impl SettingsTab {
    pub const ALL: [Self; 4] = [Self::Presets, Self::Palette, Self::Typography, Self::Icons];
    pub fn name(self) -> &'static str {
        match self {
            Self::Presets => "Пресеты",
            Self::Palette => "Палитра",
            Self::Typography => "Шрифт и геометрия",
            Self::Icons => "Иконки",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SettingsFocus {
    #[default]
    Menu,
    Tabs,
    Parameters,
}
#[derive(Default)]
pub struct SettingsView {
    pub section: SettingsSection,
    pub tab: SettingsTab,
    pub focus: SettingsFocus,
    pub selected: usize,
    pub offset: usize,
    pub capacity: usize,
    pub parameters_area: Rect,
    pub sample_viewport: Rect,
    pub tabs_area: Rect,
    pub modifiers: [bool; 3],
    pub binding_offset: usize,
    pub binding_capacity: usize,
}
#[derive(Clone)]
pub enum SettingsEdit {
    PresetSave(Appearance),
    PresetRename(u64),
    PaletteImport(Theme),
    PaletteExport(crate::appearance::PaletteFile),
    FontSize,
    TileSize(TilePart, Option<ViewMenu>),
    TypeaheadTimeout,
    Color { theme: Theme, token: String },
}
impl SettingsEdit {
    pub fn title(&self) -> &'static str {
        match self {
            Self::PresetSave(_) => "Сохранить оформление · название",
            Self::PresetRename(_) => "Переименовать пресет",
            Self::PaletteImport(_) => "Импорт палитры · полный путь JSON",
            Self::PaletteExport(_) => "Экспорт палитры · новый JSON-файл",
            Self::FontSize => "Размер шрифта · 10–32",
            Self::TileSize(TilePart::Icon, _) => "Масштаб значка · 50-200%",
            Self::TileSize(TilePart::Name, _) => "Имя файла · 10-32 пикс.",
            Self::TileSize(TilePart::Details, _) => "Дата и размер · 10-32 пикс.",
            Self::TypeaheadTimeout => "Сброс набора · секунды (0,1–30)",
            Self::Color { .. } => "Цвет · #RRGGBB",
        }
    }
}
#[derive(Clone)]
pub enum SettingControl {
    Profile(ProfileControl),
    TypeaheadTimeout,
    SidebarMode,
    PreviewMode,
    Animations,
    AutoFolderSizes,
    Extensions,
    Desktop(crate::desktop::InstallAction),
    RestoreSession,
    RetrySessionSave,
    IconMode,
    Thumbnails,
    TileSize(TilePart),
    ResetTileSizes,
    Theme(Theme),
    ResetAppearance,
    Color(String),
    ResetPalette,
    Font,
    FontSize,
    Borders,
    Corners,
    Binding(usize),
    ResetBindings,
}
pub struct SettingRow {
    pub label: String,
    pub value: String,
    pub description: String,
    pub control: SettingControl,
    pub adjustable: bool,
    pub color: Option<[u8; 3]>,
}
fn cycle<T: Copy + PartialEq>(current: T, all: &[T], direction: isize) -> T {
    let index = all.iter().position(|v| *v == current).unwrap_or(0) as isize;
    all[(index + direction).rem_euclid(all.len() as isize) as usize]
}
impl App {
    pub(super) fn edit_tile_size(&mut self, part: TilePart, origin: Option<ViewMenu>) {
        let text = part.value(&self.settings.appearance).to_string();
        let len = text.len();
        self.begin_edit(
            EditKind::Setting(SettingsEdit::TileSize(part, origin)),
            text,
            0..len,
        );
    }

    pub(super) fn setting_parent(&self, edit: &SettingsEdit) -> Option<Dialog> {
        match edit {
            SettingsEdit::TileSize(_, Some(menu)) => {
                menu.valid(self).then(|| Dialog::View(menu.clone()))
            }
            _ => Some(Dialog::Settings),
        }
    }

    pub fn settings_rows(&self) -> Vec<SettingRow> {
        let mut rows = Vec::new();
        let mut push =
            |label: String, value: String, description: String, control, adjustable, color| {
                rows.push(SettingRow {
                    label,
                    value,
                    description,
                    control,
                    adjustable,
                    color,
                })
            };
        if self.settings_view.section == SettingsSection::Profiles {
            for (label, value, control, help) in [
                (
                    "Сохранить оформление",
                    "Сохранить…",
                    ProfileControl::Save,
                    "Сохранить цвета текущей темы, шрифт, рамки, иконки и настройки панелей под своим именем.",
                ),
                (
                    "Импорт палитры",
                    "Указать файл…",
                    ProfileControl::Import,
                    "Применить цвета из JSON к текущей теме. Остальные настройки сохраняются.",
                ),
                (
                    "Экспорт палитры",
                    "Новый файл…",
                    ProfileControl::Export,
                    "Сохранить цвета текущей темы в новый JSON-файл. Существующие файлы не перезаписываются.",
                ),
            ] {
                push(
                    label.into(),
                    value.into(),
                    help.into(),
                    SettingControl::Profile(control),
                    false,
                    None,
                );
            }
            for p in &self.settings.appearance_presets {
                push(
                    p.name.clone(),
                    "Применить".into(),
                    format!(
                        "{} · {} · {}\nF2 — переименовать, Delete — удалить пресет",
                        p.name,
                        p.appearance.theme.name(),
                        p.appearance.font.name()
                    ),
                    SettingControl::Profile(ProfileControl::Apply(p.id)),
                    false,
                    None,
                );
            }
        } else if self.settings_view.section == SettingsSection::Navigation {
            push(
                "Сброс набора".into(),
                format!("{} с", self.settings.typeahead_timeout_ms as f64 / 1000.0),
                "Подсветка файла по набранному имени. Пауза после последнего символа очищает набор. Например: 0,2 или 2 секунды. Backspace стирает набор; переход к родителю — по назначенной команде «Родительская папка» (по умолчанию Ctrl+Backspace). Нажмите значение, чтобы ввести время.".into(),
                SettingControl::TypeaheadTimeout, true, None,
            );
        } else if self.settings_view.section == SettingsSection::Panels {
            for (label, value, control, help) in [
                (
                    "Боковая панель",
                    self.settings.appearance.sidebar_mode.name(),
                    SettingControl::SidebarMode,
                    "Автоматически: скрывать при нехватке ширины. Кнопка «Места» открывает скрытую панель поверх списка.",
                ),
                (
                    "Предпросмотр",
                    self.settings.appearance.preview_mode.name(),
                    SettingControl::PreviewMode,
                    "Автоматически: скрывать при нехватке ширины. Кнопка «Превью» открывает скрытую панель. F3 включает и выключает предпросмотр.",
                ),
                (
                    "Анимации индикаторов",
                    if self.settings.appearance.animations {
                        "Включены"
                    } else {
                        "Выключены"
                    },
                    SettingControl::Animations,
                    "Движение индикаторов занятости. Файлы и панели остаются на месте; наведение не меняет расположение.",
                ),
                (
                    "Размеры папок",
                    if self.settings.auto_folder_sizes {
                        "Включены"
                    } else {
                        "Выключены"
                    },
                    SettingControl::AutoFolderSizes,
                    "Считать содержимое видимых папок по очереди в фоне. Обход больших папок нагружает процессор и диск. F5 обновляет размеры.",
                ),
            ] {
                push(label.into(), value.into(), help.into(), control, true, None);
            }
        } else if self.settings_view.section == SettingsSection::Shortcuts {
            push(
                "Сбросить все сочетания".into(),
                "Восстановить".into(),
                "Вернуть стандартные сочетания для всех команд, включая дополнительные клавиши."
                    .into(),
                SettingControl::ResetBindings,
                false,
                None,
            );
            for (index, binding) in self.settings.bindings.iter().enumerate() {
                push(
                    binding.action.name().into(),
                    binding.key.label(),
                    format!(
                        "{}: Enter — назначить, Delete — вернуть исходную клавишу. Совпадающие и зарезервированные сочетания отклоняются.",
                        binding.action.name()
                    ),
                    SettingControl::Binding(index),
                    false,
                    None,
                );
            }
        } else if self.settings_view.section == SettingsSection::Desktop {
            for (label, action, help) in [
                (
                    "Ярлык приложения",
                    crate::desktop::InstallAction::Install,
                    "Установить ярлык GUI Basalgrim в меню приложений. Используется текущая сборка, путь к ней должен оставаться доступным.",
                ),
                (
                    "Менеджер по умолчанию",
                    crate::desktop::InstallAction::Default,
                    "Назначить Basalgrim для открытия папок и запросов «Показать в папке». Если FileManager1 занят, потребуется новый сеанс рабочего стола.",
                ),
                (
                    "Вернуть прежний",
                    crate::desktop::InstallAction::Restore,
                    "Восстановить сохранённый предыдущий менеджер. Позднейший выбор другого приложения не перезаписывается.",
                ),
            ] {
                push(
                    label.into(),
                    if self.desktop.working {
                        "Подождите"
                    } else {
                        "Применить"
                    }
                    .into(),
                    format!("{help}\n{}", self.desktop.status),
                    SettingControl::Desktop(action),
                    false,
                    None,
                );
            }
            push(
                "Расширения".into(),
                "Открыть".into(),
                "Установка, включение и команды расширений".into(),
                SettingControl::Extensions,
                false,
                None,
            );
        } else if self.settings_view.section == SettingsSection::Session {
            let mut description = "Восстанавливать вкладки, каталоги и активную панель при запуске без указанного пути. Выбор файлов и буфер обмена не сохраняются.".to_string();
            if let Some(error) = &self.session_load_error {
                description.push_str(&format!(" {error}"));
            }
            push(
                "Восстанавливать сессию".into(),
                if self.settings.restore_session {
                    "Включено"
                } else {
                    "Выключено"
                }
                .into(),
                description,
                SettingControl::RestoreSession,
                true,
                None,
            );
            if self.settings.restore_session
                && let Some(error) = &self.session_save_error
            {
                push(
                    "Повторить сохранение".into(),
                    "Ошибка".into(),
                    error.clone(),
                    SettingControl::RetrySessionSave,
                    false,
                    None,
                );
            }
        } else {
            match self.settings_view.tab {
                SettingsTab::Icons => {
                    let availability = match self.icon_backend {
                        crate::icons::IconBackend::Gui => "В окне изображения доступны.",
                        crate::icons::IconBackend::Symbols => {
                            "Этот терминал не поддерживает изображения: используются символы. Выбор изображений сохранится для совместимого терминала и GUI."
                        }
                        _ => "Терминал поддерживает изображения.",
                    };
                    push(
                        "Иконки файлов".into(),
                        self.settings.appearance.icon_mode.name().into(),
                        format!(
                            "Изображения или текстовые символы. {availability} Изменение применяется сразу."
                        ),
                        SettingControl::IconMode,
                        true,
                        None,
                    );
                    push("Миниатюры файлов".into(), if self.settings.appearance.thumbnails { "Включены" } else { "Выключены" }.into(), "Изображения и кадры видео вместо иконок в сетке и списке. Нужны режим иконок «Изображения» и поддержка графики; для видео — FFmpeg. Панель предпросмотра работает независимо.".into(), SettingControl::Thumbnails, true, None);
                    let gui = self.icon_backend == crate::icons::IconBackend::Gui;
                    for part in TilePart::ALL {
                        let description = match part {
                            TilePart::Icon => {
                                "От 50 до 200% в режиме «Значки». Enter для точного значения."
                            }
                            _ if !gui => "Для окна Basalgrim. В терминале шрифт задает терминал.",
                            TilePart::Name => {
                                "Шрифт имени в режиме «Значки». Введите от 10 до 32 пикселей."
                            }
                            TilePart::Details => {
                                "Шрифт даты, размера и пути. Введите от 10 до 32 пикселей."
                            }
                        };
                        push(
                            part.label(gui).into(),
                            part.display(&self.settings.appearance),
                            description.into(),
                            SettingControl::TileSize(part),
                            true,
                            None,
                        );
                    }
                    push(
                        "Размеры в сетке".into(),
                        "Сбросить".into(),
                        "Вернуть масштаб 100% и подобрать оба шрифта по размеру текста интерфейса."
                            .into(),
                        SettingControl::ResetTileSizes,
                        false,
                        None,
                    );
                }
                SettingsTab::Presets => {
                    for theme in Theme::ALL {
                        push(theme.name().into(),if theme==self.settings.appearance.theme {"Текущая"} else {"Применить"}.into(),"Палитра из Almavorn. Применяется сразу; выбранные шрифт и геометрия сохраняются.".into(),SettingControl::Theme(theme),false,None);
                    }
                    push("Сбросить оформление".into(),"Molten-Zharr".into(),"Вернуть исходные тему, цвета, шрифт, размер и рамки. Файловые настройки и клавиши сохраняются.".into(),SettingControl::ResetAppearance,false,None);
                }
                SettingsTab::Palette => {
                    let palette = self.settings.appearance.palette();
                    for role in preferences::roles() {
                        let color = palette[&role.token];
                        push(
                            preferences::role_name(&role.token).into(),
                            preferences::color_hex(color),
                            role.role_ru.clone(),
                            SettingControl::Color(role.token.clone()),
                            false,
                            Some(color),
                        );
                    }
                    push("Сбросить цвета темы".into(),"Восстановить".into(),"Удалить изменения цветов только текущей темы. Цвета остальных тем сохраняются.".into(),SettingControl::ResetPalette,false,None);
                }
                SettingsTab::Typography => {
                    let appearance = &self.settings.appearance;
                    let font_note = "В окне шрифт меняется сразу. В TUI шрифт и размер задаются терминалом; выбор сохраняется для оконного запуска.";
                    push(
                        "Шрифт".into(),
                        appearance.font.name().into(),
                        font_note.into(),
                        SettingControl::Font,
                        true,
                        None,
                    );
                    push(
                        "Размер шрифта".into(),
                        appearance.font_size.to_string(),
                        format!("10–32 пикселя. ←/→ — один шаг, Enter — ввести число. {font_note}"),
                        SettingControl::FontSize,
                        true,
                        None,
                    );
                    push(
                        "Рамки".into(),
                        appearance.borders.name().into(),
                        "Без рамки, одинарные, двойные или толстые. Применяется в GUI и TUI."
                            .into(),
                        SettingControl::Borders,
                        true,
                        None,
                    );
                    push("Углы".into(),appearance.corners.name().into(),"Прямые или скруглённые углы одинарной рамки. Для двойной и толстой рамки используются её собственные углы.".into(),SettingControl::Corners,true,None);
                }
            }
        }
        rows
    }
    pub fn preferences_changed(&mut self) {
        self.design.revision = self.design.revision.wrapping_add(1);
        if let Some(session) = &mut self.session {
            session.set_enabled(self.settings.restore_session);
        }
        self.settings_dirty = true;
        self.settings_save_error = None;
        self.message("Настройки изменены", false);
    }
    pub fn settings_section(&mut self, section: SettingsSection) {
        self.design.revision = self.design.revision.wrapping_add(1);
        self.design.status.clear();
        self.settings_view.section = section;
        self.settings_view.focus = SettingsFocus::Menu;
        self.settings_view.selected = 0;
        self.settings_view.offset = 0;
    }
    pub fn settings_tab(&mut self, tab: SettingsTab) {
        self.design.revision = self.design.revision.wrapping_add(1);
        self.settings_view.tab = tab;
        self.settings_view.section = SettingsSection::Themes;
        self.settings_view.focus = SettingsFocus::Tabs;
        self.settings_view.selected = 0;
        self.settings_view.offset = 0;
    }
    pub fn setting(&mut self, index: usize, activate: bool, direction: isize) {
        let Some(row) = self.settings_rows().into_iter().nth(index) else {
            return;
        };
        self.settings_view.selected = index;
        self.settings_view.focus = SettingsFocus::Parameters;
        if !activate && !row.adjustable {
            return;
        }
        let appearance = &mut self.settings.appearance;
        match row.control {
            SettingControl::TypeaheadTimeout if !activate => {
                self.settings.typeahead_timeout_ms = self
                    .settings
                    .typeahead_timeout_ms
                    .saturating_add_signed(direction.signum() as i64 * 100)
                    .clamp(100, 30_000);
            }
            SettingControl::TypeaheadTimeout => {
                let text = (self.settings.typeahead_timeout_ms as f64 / 1000.0).to_string();
                let len = text.len();
                self.begin_edit(
                    EditKind::Setting(SettingsEdit::TypeaheadTimeout),
                    text,
                    0..len,
                );
                return;
            }
            SettingControl::Profile(control) => {
                self.profile_control(self.design.revision, control);
                return;
            }
            SettingControl::SidebarMode => {
                appearance.sidebar_mode = cycle(appearance.sidebar_mode, &PanelMode::ALL, direction)
            }
            SettingControl::PreviewMode => {
                appearance.preview_mode = cycle(appearance.preview_mode, &PanelMode::ALL, direction)
            }
            SettingControl::Animations => appearance.animations = !appearance.animations,
            SettingControl::AutoFolderSizes => {
                self.settings.auto_folder_sizes = !self.settings.auto_folder_sizes;
            }
            SettingControl::Extensions => {
                self.open_extensions(false, false);
                return;
            }
            SettingControl::Desktop(action) => {
                self.desktop_install(action);
                return;
            }
            SettingControl::RestoreSession => {
                self.settings.restore_session = !self.settings.restore_session
            }
            SettingControl::RetrySessionSave => {
                self.retry_session_save();
                return;
            }
            SettingControl::Thumbnails => appearance.thumbnails = !appearance.thumbnails,
            SettingControl::TileSize(part) if !activate => part.adjust(appearance, direction),
            SettingControl::TileSize(part) => {
                self.edit_tile_size(part, None);
                return;
            }
            SettingControl::ResetTileSizes => appearance.tile_sizes = Default::default(),
            SettingControl::IconMode => {
                appearance.icon_mode = cycle(appearance.icon_mode, &IconMode::ALL, direction)
            }
            SettingControl::Theme(theme) => appearance.theme = theme,
            SettingControl::ResetAppearance => *appearance = Appearance::default(),
            SettingControl::ResetPalette => {
                appearance.colors.remove(&appearance.theme);
            }
            SettingControl::Font => {
                appearance.font = cycle(appearance.font, &FontFace::ALL, direction)
            }
            SettingControl::FontSize if !activate => {
                appearance.font_size = appearance
                    .font_size
                    .saturating_add_signed(direction as i16)
                    .clamp(MIN_FONT_SIZE, MAX_FONT_SIZE)
            }
            SettingControl::Borders => {
                appearance.borders = cycle(appearance.borders, &BorderWeight::ALL, direction)
            }
            SettingControl::Corners => {
                appearance.corners = cycle(appearance.corners, &Corners::ALL, direction)
            }
            SettingControl::ResetBindings => self.settings.bindings = input::default_bindings(),
            SettingControl::FontSize => {
                let text = appearance.font_size.to_string();
                let len = text.len();
                self.begin_edit(EditKind::Setting(SettingsEdit::FontSize), text, 0..len);
                return;
            }
            SettingControl::Color(token) => {
                let text = preferences::color_hex(appearance.palette()[&token]);
                let kind = EditKind::Setting(SettingsEdit::Color {
                    theme: appearance.theme,
                    token,
                });
                let len = text.len();
                self.begin_edit(kind, text, 0..len);
                return;
            }
            SettingControl::Binding(index) => {
                self.settings_view.modifiers = [false; 3];
                self.settings_view.binding_offset = 0;
                self.dialog = Some(Dialog::CaptureBinding { index, error: None });
                return;
            }
        }
        self.preferences_changed();
    }
    pub(super) fn submit_setting(&mut self, edit: SettingsEdit, text: &str) -> anyhow::Result<()> {
        match edit {
            SettingsEdit::TypeaheadTimeout => {
                let seconds = text.trim().replace(',', ".").parse::<f64>().map_err(|_| {
                    anyhow::anyhow!("Введите секунды от 0,1 до 30, например 0,2 или 2")
                })?;
                anyhow::ensure!(
                    (0.1..=30.0).contains(&seconds),
                    "Введите секунды от 0,1 до 30"
                );
                self.settings.typeahead_timeout_ms = (seconds * 1000.0).round() as u64;
            }
            SettingsEdit::PresetSave(saved) => self.save_preset(None, Some(saved), text)?,
            SettingsEdit::PresetRename(id) => self.save_preset(Some(id), None, text)?,
            SettingsEdit::PaletteImport(theme) => {
                return self.palette_file(
                    crate::appearance::Request::Import(crate::appearance::palette_path(text)?),
                    theme,
                );
            }
            SettingsEdit::PaletteExport(palette) => {
                return self.palette_file(
                    crate::appearance::Request::Export {
                        path: crate::appearance::palette_path(text)?,
                        palette,
                    },
                    self.settings.appearance.theme,
                );
            }
            SettingsEdit::TileSize(part, _) => {
                let (min, max) = part.bounds();
                let Some(value) = text
                    .trim()
                    .parse::<u16>()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                else {
                    anyhow::bail!("Введите целое число от {min} до {max}");
                };
                part.set(&mut self.settings.appearance.tile_sizes, value);
            }
            SettingsEdit::FontSize => {
                let size = text
                    .trim()
                    .parse::<u16>()
                    .map_err(|_| anyhow::anyhow!("Введите число от 10 до 32"))?;
                anyhow::ensure!(
                    (MIN_FONT_SIZE..=MAX_FONT_SIZE).contains(&size),
                    "Введите число от 10 до 32"
                );
                self.settings.appearance.font_size = size;
            }
            SettingsEdit::Color { theme, token } => {
                let rgb = preferences::parse_color(text)?;
                self.settings
                    .appearance
                    .colors
                    .entry(theme)
                    .or_default()
                    .insert(token, rgb);
            }
        }
        self.preferences_changed();
        Ok(())
    }
    pub fn capture_binding(&mut self, index: usize, key: KeyPress) {
        let key = key.normalized();
        let result = (|| {
            let binding = self
                .settings
                .bindings
                .get(index)
                .ok_or_else(|| anyhow::anyhow!("Команда не найдена"))?;
            input::validate_binding(binding.action, key)?;
            if let Some(other) = self
                .settings
                .bindings
                .iter()
                .enumerate()
                .find(|(i, b)| *i != index && b.key.normalized() == key)
            {
                anyhow::bail!("{} уже назначено: {}", key.label(), other.1.action.name());
            }
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.settings.bindings[index].key = key;
                self.preferences_changed();
                self.dialog = Some(Dialog::Settings);
            }
            Err(error) => {
                self.dialog = Some(Dialog::CaptureBinding {
                    index,
                    error: Some(format!("{error:#}")),
                })
            }
        }
    }
    pub fn reset_binding(&mut self, index: usize) {
        let Some(binding) = self.settings.bindings.get(index) else {
            return;
        };
        let ordinal = self.settings.bindings[..index]
            .iter()
            .filter(|b| b.action == binding.action)
            .count();
        if let Some(default) = input::default_bindings()
            .iter()
            .filter(|b| b.action == binding.action)
            .nth(ordinal)
        {
            self.capture_binding(index, default.key);
        }
    }
    pub(super) fn settings_key(&mut self, press: KeyPress) {
        let KeyPress { key, shift, .. } = press;
        if key == Key::Escape {
            self.dialog = None;
            return;
        }
        if press.ctrl && key == Key::Char('s') {
            self.settings_save_error = None;
            self.settings_dirty = true;
            return;
        }
        if self.settings.action_for(press) == Some(Action::Quit) && (press.ctrl || press.alt) {
            self.action(Action::Quit);
            return;
        }
        let focus = self.settings_view.focus;
        if self.settings_view.section == SettingsSection::Profiles
            && focus == SettingsFocus::Parameters
            && matches!(key, Key::F(2) | Key::Delete)
            && let Some(SettingRow {
                control: SettingControl::Profile(ProfileControl::Apply(id)),
                ..
            }) = self.settings_rows().get(self.settings_view.selected)
        {
            self.profile_control(
                self.design.revision,
                if key == Key::Delete {
                    ProfileControl::Remove(*id)
                } else {
                    ProfileControl::Rename(*id)
                },
            );
            return;
        }
        match key {
            Key::Tab => {
                let focuses = if self.settings_view.section == SettingsSection::Themes {
                    &[
                        SettingsFocus::Menu,
                        SettingsFocus::Tabs,
                        SettingsFocus::Parameters,
                    ][..]
                } else {
                    &[SettingsFocus::Menu, SettingsFocus::Parameters][..]
                };
                self.settings_view.focus = cycle(focus, focuses, if shift { -1 } else { 1 });
            }
            Key::Right | Key::Enter if focus == SettingsFocus::Menu => {
                self.settings_view.focus = if self.settings_view.section == SettingsSection::Themes
                {
                    SettingsFocus::Tabs
                } else {
                    SettingsFocus::Parameters
                }
            }
            Key::Enter if focus == SettingsFocus::Tabs => {
                self.settings_view.focus = SettingsFocus::Parameters
            }
            Key::Left | Key::Right if focus == SettingsFocus::Tabs => self.settings_tab(cycle(
                self.settings_view.tab,
                &SettingsTab::ALL,
                if key == Key::Left { -1 } else { 1 },
            )),
            Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown => self
                .settings_move(match key {
                    Key::Up => -1,
                    Key::Down => 1,
                    Key::Home => isize::MIN,
                    Key::End => isize::MAX,
                    Key::PageUp => -(self.settings_view.capacity.max(1) as isize),
                    _ => self.settings_view.capacity.max(1) as isize,
                }),
            Key::Enter | Key::Char(' ') if focus == SettingsFocus::Parameters => {
                self.setting(self.settings_view.selected, true, 1)
            }
            Key::Left | Key::Right if focus == SettingsFocus::Parameters => self.setting(
                self.settings_view.selected,
                false,
                if key == Key::Left { -1 } else { 1 },
            ),
            Key::Delete if focus == SettingsFocus::Parameters => {
                if let Some(row) = self.settings_rows().get(self.settings_view.selected)
                    && let SettingControl::Binding(index) = row.control
                {
                    self.reset_binding(index);
                }
            }
            _ => {}
        }
    }
    pub(super) fn settings_move(&mut self, direction: isize) {
        match self.settings_view.focus {
            SettingsFocus::Menu => {
                let index = SettingsSection::ALL
                    .iter()
                    .position(|s| *s == self.settings_view.section)
                    .unwrap_or(0)
                    .saturating_add_signed(direction)
                    .min(SettingsSection::ALL.len() - 1);
                self.settings_section(SettingsSection::ALL[index]);
            }
            SettingsFocus::Tabs => self.settings_tab(cycle(
                self.settings_view.tab,
                &SettingsTab::ALL,
                direction.clamp(-1, 1),
            )),
            SettingsFocus::Parameters => {
                self.settings_view.selected = self
                    .settings_view
                    .selected
                    .saturating_add_signed(direction)
                    .min(self.settings_rows().len().saturating_sub(1))
            }
        }
    }
}
