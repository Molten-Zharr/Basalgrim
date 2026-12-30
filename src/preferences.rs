//! Appearance settings adapted from Almavorn's palette roles and font/geometry controls.
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, sync::OnceLock};

pub const MIN_FONT_SIZE: u16 = 10;
pub const MAX_FONT_SIZE: u16 = 32;

/// None tracks the application font until a specific size is chosen.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct TileSizes {
    pub icon_percent: u16,
    pub name_px: Option<u16>,
    pub details_px: Option<u16>,
}

impl Default for TileSizes {
    fn default() -> Self {
        Self {
            icon_percent: 100,
            name_px: None,
            details_px: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TilePart {
    Icon,
    Name,
    Details,
}

impl TilePart {
    pub const ALL: [Self; 3] = [Self::Icon, Self::Name, Self::Details];

    pub fn label(self, gui: bool) -> &'static str {
        match self {
            Self::Icon => "Значок и миниатюра",
            Self::Name if gui => "Имя файла",
            Self::Name => "Имя файла (окно)",
            Self::Details if gui => "Дата и размер",
            Self::Details => "Дата и размер (окно)",
        }
    }
    pub fn bounds(self) -> (u16, u16) {
        match self {
            Self::Icon => (50, 200),
            Self::Name | Self::Details => (MIN_FONT_SIZE, MAX_FONT_SIZE),
        }
    }
    pub fn value(self, appearance: &Appearance) -> u16 {
        let sizes = appearance.tile_sizes;
        let base = appearance.font_size;
        match self {
            Self::Icon => sizes.icon_percent,
            Self::Name => sizes.name_px.unwrap_or(base),
            Self::Details => sizes
                .details_px
                .unwrap_or_else(|| (base * 4).div_ceil(5).max(14).min(base)),
        }
    }
    pub fn display(self, appearance: &Appearance) -> String {
        let value = self.value(appearance);
        match self {
            Self::Icon => format!("{value}%"),
            Self::Name | Self::Details => format!("{value} пикс."),
        }
    }
    pub fn set(self, sizes: &mut TileSizes, value: u16) {
        let (min, max) = self.bounds();
        let value = value.clamp(min, max);
        match self {
            Self::Icon => sizes.icon_percent = value,
            Self::Name => sizes.name_px = Some(value),
            Self::Details => sizes.details_px = Some(value),
        }
    }
    pub fn adjust(self, appearance: &mut Appearance, direction: isize) {
        let step = if self == Self::Icon { 25 } else { 1 };
        let current = self.value(appearance);
        let (min, max) = self.bounds();
        let value = current
            .saturating_add_signed(step * direction.signum() as i16)
            .clamp(min, max);
        if value != current {
            self.set(&mut appearance.tile_sizes, value);
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum IconMode {
    #[default]
    Images,
    Symbols,
}
impl IconMode {
    pub const ALL: [Self; 2] = [Self::Images, Self::Symbols];
    pub fn name(self) -> &'static str {
        match self {
            Self::Images => "Изображения",
            Self::Symbols => "Символы",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum FontFace {
    #[default]
    FiraCode,
    FiraCodeBold,
    DejaVuMono,
}
impl FontFace {
    pub const ALL: [Self; 3] = [Self::FiraCode, Self::FiraCodeBold, Self::DejaVuMono];
    pub fn name(self) -> &'static str {
        match self {
            Self::FiraCode => "Fira Code",
            Self::FiraCodeBold => "Fira Code Bold",
            Self::DejaVuMono => "DejaVu Sans Mono",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum BorderWeight {
    None,
    #[default]
    Single,
    Double,
    Thick,
}
impl BorderWeight {
    pub const ALL: [Self; 4] = [Self::None, Self::Single, Self::Double, Self::Thick];
    pub fn name(self) -> &'static str {
        match self {
            Self::None => "Без рамки",
            Self::Single => "Одинарная",
            Self::Double => "Двойная",
            Self::Thick => "Толстая",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Corners {
    Square,
    #[default]
    Rounded,
}
impl Corners {
    pub const ALL: [Self; 2] = [Self::Square, Self::Rounded];
    pub fn name(self) -> &'static str {
        match self {
            Self::Square => "Прямые",
            Self::Rounded => "Скруглённые",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    #[default]
    MoltenZharr,
    ClassicAmber,
    ClassicViolet,
    Light,
}
impl Theme {
    pub const ALL: [Self; 4] = [
        Self::MoltenZharr,
        Self::ClassicAmber,
        Self::ClassicViolet,
        Self::Light,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::MoltenZharr => "Molten-Zharr",
            Self::ClassicAmber => "Classic Amber",
            Self::ClassicViolet => "Classic Violet",
            Self::Light => "Light",
        }
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Appearance {
    pub theme: Theme,
    pub font: FontFace,
    pub font_size: u16,
    pub borders: BorderWeight,
    pub corners: Corners,
    pub icon_mode: IconMode,
    pub thumbnails: bool,
    pub tile_sizes: TileSizes,
    pub sidebar_mode: PanelMode,
    pub preview_mode: PanelMode,
    pub animations: bool,
    pub colors: BTreeMap<Theme, BTreeMap<String, [u8; 3]>>,
}
impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: Theme::default(),
            font: FontFace::default(),
            font_size: 16,
            borders: BorderWeight::default(),
            corners: Corners::default(),
            icon_mode: IconMode::default(),
            thumbnails: true,
            tile_sizes: TileSizes::default(),
            sidebar_mode: PanelMode::Auto,
            preview_mode: PanelMode::Auto,
            animations: false,
            colors: BTreeMap::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum PanelMode {
    #[default]
    Auto,
    Always,
    Hidden,
}
impl PanelMode {
    pub const ALL: [Self; 3] = [Self::Auto, Self::Always, Self::Hidden];
    pub fn name(self) -> &'static str {
        match self {
            Self::Auto => "Автоматически",
            Self::Always => "Показывать",
            Self::Hidden => "Скрывать",
        }
    }
}

#[derive(Deserialize)]
pub struct ColorRole {
    pub token: String,
    pub hex: String,
    pub role_ru: String,
}
pub fn roles() -> &'static [ColorRole] {
    static ROLES: OnceLock<Vec<ColorRole>> = OnceLock::new();
    ROLES.get_or_init(|| {
        #[derive(Deserialize)]
        struct Brand {
            colors: Vec<ColorRole>,
        }
        serde_json::from_str::<Brand>(include_str!("../assets/brand/molten-zharr.json"))
            .expect("Bundled palette is valid")
            .colors
    })
}
pub fn parse_color(value: &str) -> Result<[u8; 3]> {
    let value = value.trim().strip_prefix('#').unwrap_or(value.trim());
    ensure!(
        value.len() == 6 && value.is_ascii(),
        "Укажите цвет в формате #RRGGBB"
    );
    let value = u32::from_str_radix(value, 16)
        .map_err(|_| anyhow::anyhow!("Укажите цвет в формате #RRGGBB"))?;
    Ok([(value >> 16) as u8, (value >> 8) as u8, value as u8])
}
pub fn color_hex([r, g, b]: [u8; 3]) -> String {
    format!("#{r:02X}{g:02X}{b:02X}")
}
pub fn role_name(token: &str) -> &'static str {
    match token {
        "background" => "Фон",
        "text" => "Текст",
        "button_text" => "Текст кнопок",
        "active" => "Активная рамка",
        "sidebar_title" => "Заголовки",
        "error" => "Ошибка",
        "inactive_file_border" => "Рамка файлов",
        "inactive_panel_border" => "Рамка панелей",
        "gradient_dark" => "Тёмный градиент",
        "folder_icon" => "Значок папки",
        "selection_accent" => "Акцент выделения",
        "confirm_background" => "Подтверждение",
        "help_heading" => "Заголовки справки",
        "folder_path" => "Путь папки",
        "separator" => "Разделители",
        "selected_file_background" => "Фон выделения",
        _ => "Цвет",
    }
}
pub fn base_colors(theme: Theme) -> BTreeMap<String, [u8; 3]> {
    let mut colors: BTreeMap<_, _> = roles()
        .iter()
        .map(|r| {
            (
                r.token.clone(),
                parse_color(&r.hex).expect("Bundled color is valid"),
            )
        })
        .collect();
    if theme != Theme::MoltenZharr {
        for (role, rgb) in [
            ("background", [18, 22, 29]),
            ("text", [223, 228, 238]),
            ("active", [232, 158, 74]),
            ("inactive_panel_border", [138, 153, 175]),
            ("inactive_file_border", [138, 153, 175]),
            ("folder_path", [138, 153, 175]),
            ("selected_file_background", [49, 61, 78]),
            ("error", [255, 119, 135]),
        ] {
            colors.insert(role.into(), rgb);
        }
    }
    if theme == Theme::ClassicViolet {
        colors.insert("active".into(), [188, 125, 228]);
    }
    if theme == Theme::Light {
        // Define every role so the light preset never inherits vivid brand accents.
        for (role, rgb) in [
            ("background", [239, 242, 246]),
            ("text", [48, 59, 72]),
            ("button_text", [48, 59, 72]),
            ("active", [76, 100, 126]),
            ("sidebar_title", [79, 95, 112]),
            ("error", [164, 64, 74]),
            ("inactive_file_border", [157, 169, 181]),
            ("inactive_panel_border", [170, 180, 191]),
            ("gradient_dark", [98, 117, 138]),
            ("folder_icon", [78, 101, 125]),
            ("selection_accent", [110, 94, 123]),
            ("confirm_background", [213, 225, 233]),
            ("help_heading", [72, 106, 99]),
            ("folder_path", [87, 101, 115]),
            ("separator", [96, 108, 122]),
            ("selected_file_background", [215, 226, 236]),
        ] {
            colors.insert(role.into(), rgb);
        }
    }
    colors
}
impl Appearance {
    pub fn palette(&self) -> BTreeMap<String, [u8; 3]> {
        let mut palette = base_colors(self.theme);
        if let Some(overrides) = self.colors.get(&self.theme) {
            palette.extend(overrides.clone());
        }
        palette
    }
    pub fn normalize(&mut self) -> Result<()> {
        self.font_size = self.font_size.clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        let sizes = &mut self.tile_sizes;
        let (min, max) = TilePart::Icon.bounds();
        sizes.icon_percent = sizes.icon_percent.clamp(min, max);
        for size in [&mut sizes.name_px, &mut sizes.details_px]
            .into_iter()
            .flatten()
        {
            *size = (*size).clamp(MIN_FONT_SIZE, MAX_FONT_SIZE);
        }
        for palette in self.colors.values() {
            for token in palette.keys() {
                ensure!(
                    roles().iter().any(|r| &r.token == token),
                    "Неизвестная роль цвета: {token}"
                );
            }
        }
        Ok(())
    }
}
