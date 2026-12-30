//! Shared file-view policy. Column mode fills the viewport vertically, then scrolls right.
use serde::{Deserialize, Serialize};

/// The shared renderer owns the text, style and cell geometry. Only the
/// native window can rasterize a different font size inside that rectangle.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TileCaption {
    pub area: ratatui::layout::Rect,
    pub lines: Vec<String>,
    pub style: ratatui::style::Style,
    pub font_size: u16,
}

/// Ratatui cell geometry for one file pane. Zero is the default zoom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "i8")]
pub struct FileZoom(i8);
impl From<i8> for FileZoom {
    fn from(level: i8) -> Self {
        Self(level.clamp(-1, 3))
    }
}
impl FileZoom {
    pub fn step(self, mode: ViewMode, direction: i8) -> Self {
        let min = if mode == ViewMode::Icons { -1 } else { 0 };
        let current = self.0.max(min);
        let next = (current + direction.signum()).clamp(min, 3);
        if next == current { self } else { Self(next) }
    }
    pub fn tile_width(self) -> usize {
        if self.0 < 0 {
            18
        } else {
            (30 + 6 * self.0) as usize
        }
    }
    pub fn tile_height(self) -> usize {
        (11 + 2 * self.0) as usize
    }
    pub(crate) fn grid_height(self, available: u16) -> usize {
        let target = self.tile_height();
        let available = usize::from(available).max(1);
        let rows = ((available + target / 2) / target).max(1);
        (available / rows).min(target + 1)
    }
    pub(crate) fn grid_columns(self, width: u16) -> usize {
        // Compare the actual widths on both sides of a column breakpoint.
        // A 44-cell pane, for instance, fits two 22-cell icons better than one
        // stretched 44-cell tile at the default zoom.
        let target = self.tile_width();
        let available = usize::from(width);
        let count = (available / target).max(1);
        let narrower = available / (count + 1);
        if narrower >= 18 && narrower.abs_diff(target) < (available / count).abs_diff(target) {
            count + 1
        } else {
            count
        }
    }
    pub fn row_height(self) -> usize {
        1 + self.0.max(0) as usize
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ViewMode {
    Icons,
    List,
    Columns,
    Tree,
}
impl ViewMode {
    pub const ALL: [Self; 4] = [Self::Icons, Self::List, Self::Columns, Self::Tree];
    pub fn name(self) -> &'static str {
        match self {
            Self::Icons => "Значки",
            Self::List => "Список",
            Self::Columns => "Столбцы",
            Self::Tree => "Таблица с деревом",
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            Self::Icons => "Значки слева направо, затем следующая строка.",
            Self::List => "Один столбец имён. Прокрутка сверху вниз.",
            Self::Columns => {
                "Сверху вниз на высоту окна, затем вправо. Колесо прокручивает столбцы."
            }
            Self::Tree => {
                "Таблица: раскрывайте папки стрелкой рядом с именем. Двойной щелчок входит в папку."
            }
        }
    }
}
