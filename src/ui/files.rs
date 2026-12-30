use super::*;
use crate::preferences::TilePart;
use ratatui::{
    layout::Alignment,
    style::Style,
    widgets::{Row, Table},
};

fn image_slot(
    entry: &fs::Entry,
    request: u64,
    decoration: Option<&crate::folder_style::Decoration>,
    area: Rect,
    palette: Palette,
) -> crate::icons::IconSlot {
    let kind = crate::icons::IconKind::for_entry(entry);
    let rgb = |token| match palette.color(token) {
        ratatui::style::Color::Rgb(r, g, b) => [r, g, b],
        _ => unreachable!("Palette colors are RGB"),
    };
    crate::icons::IconSlot {
        source: crate::thumbnails::Source::new(entry, request),
        content: decoration.and_then(|d| d.image.clone()),
        kind,
        area,
        foreground: rgb("text"),
        accent: decoration
            .and_then(|d| d.style.color)
            .unwrap_or_else(|| rgb(kind.color_role())),
        background: rgb("background"),
    }
}

pub fn render(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    pane: usize,
    split: bool,
    palette: Palette,
) {
    app.pane_areas[pane] = area;
    let focused = app.active == pane;
    let toggle = (!split || pane == 1).then(|| {
        if split {
            " × ".to_owned()
        } else {
            format!(
                " {} {} ",
                if app.settings.dual { "×" } else { "+" },
                if area.width < 52 {
                    "2-я панель"
                } else {
                    "Вторая панель"
                }
            )
        }
    });
    let is_trash = app.trash_in(pane);
    let mode = app.settings.view_mode();
    let has_header = mode != crate::view::ViewMode::Icons && !is_trash;
    let tab = app.file_tab(pane);
    let count = tab
        .filter_run
        .as_ref()
        .map_or(tab.visible.len(), |r| r.worker.results.total);
    let counter = if has_header && (!tab.loading || tab.refreshing) && tab.error.is_none() {
        format!(" ({count})")
    } else {
        String::new()
    };
    let title = format!(
        " {}{counter} · {} ",
        if pane == 0 {
            "ФАЙЛЫ"
        } else {
            "ВТОРАЯ ПАНЕЛЬ"
        },
        if focused {
            "активна".into()
        } else {
            app.settings.shortcut(Action::NextPane)
        }
    );
    let room = area
        .width
        .saturating_sub(toggle.as_ref().map_or(0, |s| s.width() as u16) + 3);
    let title = if title.width() > usize::from(room) {
        format!(
            " {}{counter} ",
            if pane == 0 {
                "ФАЙЛЫ"
            } else {
                "ПАНЕЛЬ 2"
            }
        )
    } else {
        title
    };
    let block =
        panel(palette, title, focused).border_style(palette.text().fg(palette.color(if focused {
            "active"
        } else {
            "inactive_file_border"
        })));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if let Some(label) = toggle {
        let width = (label.width() as u16).min(area.width.saturating_sub(2));
        let rect = Rect::new(area.right() - width - 1, area.y, width, 1);
        frame.render_widget(Paragraph::new(label).style(palette.accent()), rect);
        hit(app, rect, Target::Action(Action::Dual));
    }
    if inner.height < 4 {
        return;
    }
    let compact = inner.height < 9;
    let parts = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(if compact { 1 } else { 2 }),
        Constraint::Length(u16::from(!compact && !has_header)),
        Constraint::Min(1),
        Constraint::Length(if compact { 0 } else { 1 }),
        Constraint::Length(1),
    ])
    .split(inner);
    tabs(app, frame, parts[0], pane, palette);
    super::path::bar(
        app,
        frame,
        Rect::new(parts[1].x, parts[1].bottom() - 1, parts[1].width, 1),
        pane,
        palette,
    );
    super::filtering::bar(app, frame, parts[5], pane, palette);
    if is_trash {
        super::trash::controls(app, frame, parts[2], palette);
    } else if !compact {
        use crate::{columns::Column, view::ViewMode};
        let tab = app.file_tab(pane);
        let field = tab.sort.field().0;
        let in_header = match mode {
            ViewMode::Icons => false,
            ViewMode::List => app
                .settings
                .list_columns
                .columns
                .iter()
                .any(|c| c.column == field),
            ViewMode::Columns => field == Column::Name,
            ViewMode::Tree => tree_fields(inner.width)
                .iter()
                .any(|&(column, width)| column == field && width != Constraint::Length(0)),
        };
        let mut row = if has_header {
            Rect::new(parts[1].x, parts[1].y, parts[1].width, 1)
        } else {
            parts[2]
        };
        let mut labels = Vec::new();
        if !has_header {
            labels.push(format!("Элементов {count}"));
            if !tab.filter.is_empty() {
                labels.push(format!("/ {}", tab.filter));
            }
        }
        if tab.archive.is_some() {
            labels.push("Архив: только чтение".into());
        }
        if !in_header {
            let caption = format!(" {}", field.label());
            let w = (caption.width() as u16 + 3).min(row.width);
            sort_button(
                app,
                frame,
                Rect { width: w, ..row },
                pane,
                &caption,
                palette,
            );
            row.x += w;
            row.width -= w;
        }
        if !labels.is_empty() {
            frame.render_widget(
                Paragraph::new(format!(" {}", labels.join("  ·  "))).style(palette.muted()),
                row,
            );
        }
    }
    let tab = app.file_tab(pane);
    if tab.loading && !tab.refreshing {
        frame.render_widget(
            Paragraph::new("\n Чтение каталога…").style(palette.muted()),
            parts[3],
        );
        return;
    }
    if let Some(error) = &tab.error {
        frame.render_widget(
            Paragraph::new(format!(
                "\n {error}\n\n {} — назад  ·  {} — повторить",
                app.settings.shortcut(Action::Parent),
                app.settings.shortcut(Action::Refresh)
            ))
            .style(palette.muted())
            .wrap(ratatui::widgets::Wrap { trim: false }),
            parts[3],
        );
        return;
    }
    let icon_start = app.icon_slots.len();
    if app.file_tab(pane).grouping.enabled && !app.file_tab(pane).visible.is_empty() {
        grouped(app, frame, parts[3], pane, palette);
    } else if app.settings.view_mode() == crate::view::ViewMode::Icons {
        app.file_tab_mut(pane).group_view = None;
        app.set_file_area(pane, parts[3]);
        grid(app, frame, parts[3], pane, palette);
    } else {
        app.set_file_area(
            pane,
            Rect::new(
                parts[3].x,
                parts[3].y + 1,
                parts[3].width,
                parts[3].height.saturating_sub(1),
            ),
        );
        if app.settings.view_mode() == crate::view::ViewMode::Columns {
            columns(app, frame, parts[3], pane, palette);
        } else {
            list(app, frame, parts[3], pane, palette);
        }
    }
    if app.file_tab(pane).archive.is_some() {
        for slot in &mut app.icon_slots[icon_start..] {
            slot.source = None;
        }
    }
    let owner = app.panes[pane].active;
    app.drop_region(
        app.file_areas[pane],
        pane,
        owner,
        Some(app.panes[pane].tab().cwd.clone()),
        false,
    );
    let entries = app
        .hits
        .iter()
        .filter_map(|(area, target)| match target {
            Target::Entry { pane: p, index } if *p == pane => {
                let entry = &app.file_tab(pane).entries[app.file_tab(pane).visible[*index]];
                Some((*area, entry.directory.then(|| entry.path.clone())))
            }
            Target::EntryBackground if app.file_areas[pane].contains((area.x, area.y).into()) => {
                Some((*area, Some(app.panes[pane].tab().cwd.clone())))
            }
            _ => None,
        })
        .collect::<Vec<_>>();
    for (area, destination) in entries {
        app.drop_region(area, pane, owner, destination, false);
    }
    let tab = app.file_tab(pane);
    let total = tab.visible.iter().fold(0u64, |sum, &i| {
        sum.saturating_add(if tab.entries[i].directory {
            0
        } else {
            tab.entries[i].size
        })
    });
    let footer = if is_trash {
        super::trash::details(app)
    } else if tab.filter_run.is_some() {
        format!(
            " {} · выбрано {}",
            app.filter_status(pane),
            tab.marked.len()
        )
    } else if tab.marked.is_empty() && !tab.explicit_selection {
        format!(
            " {} / {}   ·   {}",
            if tab.visible.is_empty() {
                0
            } else {
                tab.selected + 1
            },
            tab.visible.len(),
            fs::size(total)
        )
    } else {
        format!(
            " Выбрано: {}   ·   {} — отметить",
            tab.marked.len(),
            app.settings.shortcut(Action::Mark)
        )
    };
    frame.render_widget(Paragraph::new(footer).style(palette.muted()), parts[4]);
    if app.settings.view_mode() == crate::view::ViewMode::Columns && parts[4].height > 0 {
        let r = parts[4];
        let owner = crate::app::PathOwner::current(app, pane);
        let request = app.panes[pane].tab().request;
        let tab = app.file_tab(pane);
        let (first, count) = column_range(tab);
        frame.render_widget(
            Paragraph::new(format!(
                "          Столбцы {}–{} / {}",
                if count == 0 { 0 } else { first + 1 },
                (first + tab.columns).min(count),
                count
            ))
            .style(palette.muted()),
            r,
        );
        for (x, label, delta) in [(r.x, " ← ", -1), (r.x + 4, " → ", 1)] {
            let rect = Rect::new(x, r.y, 3, 1);
            frame.render_widget(Paragraph::new(label).style(palette.accent()), rect);
            hit(
                app,
                rect,
                Target::FileColumns {
                    owner: owner.clone(),
                    request,
                    delta,
                },
            );
        }
    }

    if pane == app.active
        && let Some(search) = app.typeahead()
    {
        let mut row = if parts[4].height > 0 {
            parts[4]
        } else {
            parts[5]
        };
        if app.settings.view_mode() == crate::view::ViewMode::Columns {
            let gap = row.width.min(8);
            row.x += gap;
            row.width -= gap;
        }
        if row.width > 3 {
            let label = format!(
                "{}: {}",
                if search.matched {
                    "Набор"
                } else {
                    "Нет совпадений"
                },
                search.text
            );
            app.hits.retain(|(r, _)| r.intersection(row).is_empty());
            frame.render_widget(ratatui::widgets::Clear, row);
            frame.render_widget(Block::default().style(palette.text()), row);
            frame.render_widget(
                Paragraph::new(shorten_name(&label, row.width.saturating_sub(3) as usize))
                    .style(palette.accent().add_modifier(Modifier::BOLD)),
                Rect::new(row.x, row.y, row.width - 3, 1),
            );
            let close = Rect::new(row.right() - 3, row.y, 3, 1);
            frame.render_widget(Paragraph::new(" × ").style(palette.accent()), close);
            hit(app, close, Target::ClearTypeahead);
        }
    }
    if matches!(
        app.dialog,
        Some(crate::app::Dialog::Edit {
            kind: crate::app::EditKind::Rename(_),
            ..
        })
    ) && app
        .edit_owner
        .as_ref()
        .is_some_and(|o| o.pane == pane && o.valid(app))
    {
        super::text_edit::rename_controls(
            app,
            frame,
            if parts[4].height > 0 {
                parts[4]
            } else {
                parts[5]
            },
            palette,
        );
    }
}
fn tabs(app: &mut App, frame: &mut Frame, row: Rect, pane: usize, palette: Palette) {
    if row.is_empty() {
        return;
    }
    let labels = app.panes[pane]
        .tabs
        .iter()
        .enumerate()
        .map(|(i, tab)| {
            let name = if app
                .trash
                .as_ref()
                .is_some_and(|v| v.owner.pane == pane && v.owner.tab == i)
            {
                "Корзина".into()
            } else if let Some(location) =
                app.network.location(&tab.cwd).filter(|l| l.root == tab.cwd)
            {
                location.label.clone()
            } else {
                fs::clean(
                    &tab.cwd
                        .file_name()
                        .unwrap_or_else(|| std::ffi::OsStr::new("/"))
                        .to_string_lossy(),
                )
            };
            format!(" {}:{} ", i + 1, name)
        })
        .collect::<Vec<_>>();
    let active = app.panes[pane].active;
    let closable = labels.len() > 1;
    let tab_width = |index: usize| {
        labels[index].width().min(22) as u16 + if closable && index == active { 3 } else { 0 }
    };
    let available = row.width.saturating_sub(4);
    let overflow = (0..labels.len())
        .map(|i| usize::from(tab_width(i)) + 1)
        .sum::<usize>()
        > usize::from(available);
    let budget = available
        .saturating_sub(if overflow { 8 } else { 0 })
        .max(1);
    let mut start = active;
    let mut used = tab_width(active).min(budget) + 1;
    while start > 0 && used + tab_width(start - 1) < budget {
        start -= 1;
        used += tab_width(start) + 1;
    }
    let mut x = row.x;
    if overflow {
        if start > 0 {
            let r = Rect::new(x, row.y, 3, 1);
            frame.render_widget(Paragraph::new(" ‹ ").style(palette.accent()), r);
            hit(
                app,
                r,
                Target::Tab {
                    pane,
                    index: start - 1,
                },
            );
        }
        x += 4;
    }
    let end_x = x + budget;
    let mut end = start;
    while end < labels.len() && x < end_x {
        let width = tab_width(end).min(end_x - x);
        let close_width = if closable && active == end {
            3.min(width.saturating_sub(1))
        } else {
            0
        };
        let rect = Rect::new(x, row.y, width - close_width, 1);
        frame.render_widget(
            Paragraph::new(labels[end].clone()).style(if active == end {
                palette.selection()
            } else {
                palette.muted()
            }),
            rect,
        );
        hit(app, rect, Target::Tab { pane, index: end });
        app.drop_region(
            rect,
            pane,
            end,
            Some(app.panes[pane].tabs[end].cwd.clone()),
            true,
        );
        if close_width > 0 {
            let close = Rect::new(rect.right(), row.y, close_width, 1);
            frame.render_widget(
                Paragraph::new(if close_width == 3 { " × " } else { "×" }).style(palette.accent()),
                close,
            );
            hit(
                app,
                close,
                Target::CloseTab {
                    owner: crate::app::PathOwner::current(app, pane),
                    request: app.panes[pane].tab().request,
                },
            );
        }
        x += width + 1;
        end += 1;
    }
    if overflow {
        if end < labels.len() {
            let r = Rect::new(x.min(row.right() - 7), row.y, 3, 1);
            frame.render_widget(Paragraph::new(" › ").style(palette.accent()), r);
            hit(app, r, Target::Tab { pane, index: end });
        }
        x = x.min(row.right() - 7) + 4;
    }
    let plus = Rect::new(
        x.min(row.right().saturating_sub(3)),
        row.y,
        3.min(row.width),
        1,
    );
    frame.render_widget(Paragraph::new(" + ").style(palette.accent()), plus);
    hit(app, plus, Target::NewTab { pane });
}

pub(super) fn shorten_name(name: &str, width: usize) -> String {
    if name.width() <= width {
        return name.into();
    }
    if width == 0 {
        return String::new();
    }
    let available = width - 1; // Reserve one column for the ellipsis.
    let extension_width = name
        .rsplit_once('.')
        .filter(|(stem, extension)| !stem.is_empty() && !extension.is_empty())
        .map(|(_, extension)| extension.width() + 1)
        .filter(|&width| width < available)
        .unwrap_or(0);
    let mut tail_width = (available / 2).max(extension_width);
    let mut head_width = available - tail_width;
    // Use the renderer's graphemes so wide and combined symbols stay intact.
    let span = Span::raw(name);
    let graphemes: Vec<_> = span
        .styled_graphemes(Style::default())
        .map(|grapheme| grapheme.symbol)
        .collect();
    let mut head = String::new();
    for grapheme in &graphemes {
        let width = grapheme.width();
        if width > head_width {
            break;
        }
        head.push_str(grapheme);
        head_width -= width;
    }
    let mut tail_start = graphemes.len();
    for grapheme in graphemes.iter().rev() {
        let width = grapheme.width();
        if width > tail_width {
            break;
        }
        tail_start -= 1;
        tail_width -= width;
    }
    format!("{head}…{}", graphemes[tail_start..].concat())
}

fn grid(app: &mut App, frame: &mut Frame, area: Rect, pane: usize, palette: Palette) {
    let layout = TileLayout::new(app, pane, area);
    let columns = layout.columns;
    let height = layout.height;
    let rows = (usize::from(area.height) / height).max(1);
    let count = columns * rows;
    let tab = app.file_tab_mut(pane);
    tab.columns = columns;
    tab.column_rows = 0;
    tab.page_size = count;
    let selected_row = tab.selected / columns;
    let mut top_row = tab.offset / columns;
    if tab.follow_selection {
        if selected_row < top_row {
            top_row = selected_row;
        }
        if selected_row >= top_row + rows {
            top_row = selected_row + 1 - rows;
        }
    }
    top_row = top_row.min(tab.visible.len().div_ceil(columns).saturating_sub(rows));
    tab.offset = top_row * columns;
    let start = tab.offset;
    if tab.visible.is_empty() {
        frame.render_widget(
            Paragraph::new(if app.file_tab(pane).filtered() {
                "\n Нет совпадений"
            } else {
                "\n Папка пуста"
            })
            .style(palette.muted()),
            area,
        );
        return;
    }
    for index in start..(start + count).min(tab.visible.len()) {
        let local = index - start;
        let col = local % columns;
        let row = local / columns;
        let left = area.x + (col * usize::from(area.width) / columns) as u16;
        let right = area.x + ((col + 1) * usize::from(area.width) / columns) as u16;
        let rect = Rect::new(
            left,
            area.y + (row * height) as u16,
            right - left,
            (height as u16).min(area.height.saturating_sub((row * height) as u16)),
        );
        draw_tile(app, frame, rect, pane, index, layout, palette);
    }
}
fn name_suffix(app: &App, pane: usize, entry: &fs::Entry, width: u16, show_size: bool) -> String {
    if entry.symlink {
        return " ↗".into();
    }
    if show_size
        && !app.renaming(pane, &entry.path)
        && let Some(size) = app.folder_size_label(pane, entry)
        && size.width() + 4 <= usize::from(width)
    {
        return format!(" {size}");
    }
    String::new()
}

fn size_text(app: &App, pane: usize, entry: &fs::Entry) -> String {
    app.folder_size_label(pane, entry)
        .unwrap_or_else(|| crate::columns::Column::Size.text(entry))
}

// "31.12.26 23:59 ≈1023.9 MiB" fits even when the middle dot has to go.
const DATE_SIZE_WIDTH: usize = 26;

#[derive(Clone, Copy)]
struct TileLayout {
    columns: usize,
    height: usize,
    base: u16,
    name_size: u16,
    details_size: u16,
    details_columns: usize,
    detail_lines: u16,
    gap: bool,
    sample: bool,
}

impl TileLayout {
    fn new(app: &App, pane: usize, area: Rect) -> Self {
        let zoom = app.settings.file_zoom[pane];
        let appearance = &app.settings.appearance;
        let gui = app.icon_backend == crate::icons::IconBackend::Gui;
        let base = appearance.font_size.max(1);
        let (name_size, details_size) = if gui {
            (
                TilePart::Name.value(appearance),
                TilePart::Details.value(appearance),
            )
        } else {
            // Text in a terminal always occupies whole terminal cells.
            (base, base)
        };
        let scale = usize::from(appearance.tile_sizes.icon_percent);
        let reserved = if gui && zoom.tile_width() < DATE_SIZE_WIDTH {
            3
        } else {
            4
        };
        let natural = zoom
            .grid_height(area.height)
            .saturating_sub(reserved)
            .max(1);
        let image_rows = ((natural * scale + 50) / 100).max(1);
        // Grow the cell before truncating a timestamp or squeezing the image
        // against the mark control. Keep the existing zoom for smaller sizes.
        let min_width = usize::from(
            (14 * details_size)
                .div_ceil(base)
                .max((8 * name_size).div_ceil(base)),
        ) + 2;
        let min_width = if image_rows > natural {
            // Cells are roughly twice as high as they are wide. Allow one
            // cell of rounding on either side before removing a column.
            min_width.max(2 * image_rows + 4)
        } else {
            min_width
        };
        let columns = zoom
            .grid_columns(area.width)
            .min((usize::from(area.width) / min_width).max(1));
        let band = (usize::from(area.width) / columns).saturating_sub(2);
        let details_columns = band * usize::from(base) / usize::from(details_size);
        let compact = band < DATE_SIZE_WIDTH && details_columns >= DATE_SIZE_WIDTH;
        let detail_lines = if compact { 1 } else { 2 };
        let lines = detail_lines + u16::from(app.file_tab(pane).filtered());
        let text_rows = name_size.div_ceil(base) + (lines * details_size).div_ceil(base).max(lines);
        // The extra blank row is optional. Do not lose an entire row of files
        // to padding when increasing a label by a single pixel.
        let available = usize::from(area.height).max(1);
        let body = image_rows + usize::from(text_rows);
        let gap = available > body && available / body == available / (body + 1);
        let height = (body + usize::from(gap)).min(available);
        Self {
            columns,
            height,
            base,
            name_size,
            details_size,
            details_columns,
            detail_lines,
            gap,
            sample: false,
        }
    }
}

/// Preview the actual focused entry with the same renderer as the pane.
/// It has no mark, drag, selection or file-action targets.
pub(super) fn tile_sample(app: &mut App, frame: &mut Frame, area: Rect, palette: Palette) {
    let pane = app.active;
    let tab = app.file_tab(pane);
    if tab.selected >= tab.visible.len() || area.height < 6 || area.width < 18 {
        return;
    }
    let index = tab.selected;
    menu::heading(frame, Rect { height: 1, ..area }, "Пример", palette);
    let body = Rect::new(area.x, area.y + 2, area.width, area.height - 2);
    let viewport = app.settings_view.sample_viewport;
    let viewport = if viewport.is_empty() { body } else { viewport };
    let mut layout = TileLayout::new(app, pane, viewport);
    layout.sample = true;
    let width = (viewport.width / layout.columns as u16).clamp(18, body.width);
    layout.details_columns =
        usize::from(width - 2) * usize::from(layout.base) / usize::from(layout.details_size);
    let rect = Rect::new(
        body.x + (body.width - width) / 2,
        body.y,
        width,
        (layout.height as u16).clamp(4, body.height),
    );
    draw_tile(app, frame, rect, pane, index, layout, palette);
}

fn tile_details(app: &App, pane: usize, entry: &fs::Entry, width: usize, rows: u16) -> [String; 2] {
    use crate::columns::Column;
    let tab = app.file_tab(pane);
    let trash = app.trash_in(pane);
    let date = match tab.sort.field().0 {
        field @ (Column::Created | Column::Accessed) if !trash => field,
        _ => Column::Modified,
    };
    let (label, short, secondary, second_label) = match date {
        Column::Created => ("Создан", "Созд.", Column::Modified, "Изменен"),
        Column::Accessed => ("Доступ", "Дост.", Column::Modified, "Изменен"),
        _ if trash => ("Удален", "Удал.", Column::Created, "Создан"),
        _ => ("Изменен", "Изм.", Column::Created, "Создан"),
    };
    let stamp = date.text(entry);
    let size = if entry.directory {
        app.folder_size_label(pane, entry)
            .unwrap_or_else(|| "Папка".to_owned())
    } else {
        fs::size(entry.size)
    };
    let (first, second) = if width >= DATE_SIZE_WIDTH || rows == 1 {
        let mut line = format!("{stamp} · {size}");
        if line.width() > width {
            line = format!("{stamp} {size}");
            if line.width() > width {
                return [stamp, size];
            }
        }
        // Reserve a full size before choosing the prefix. Folder sizes can
        // arrive later and must not make the date labels appear/disappear.
        let room = width.saturating_sub((DATE_SIZE_WIDTH + 2).max(line.width()));
        if label.width() < room {
            line = format!("{label} {line}");
        } else if short.width() < room {
            line = format!("{short} {line}");
        }
        let other = if !trash && rows > 1 {
            format!("{second_label} {}", secondary.text(entry))
        } else {
            String::new()
        };
        (line, other)
    } else {
        let line = if width >= 20 {
            format!("{short} {stamp}")
        } else {
            stamp
        };
        (line, size)
    };
    [first, second]
}

fn tile_caption(
    app: &mut App,
    frame: &mut Frame,
    pane: usize,
    index: usize,
    area: Rect,
    layout: TileLayout,
    palette: Palette,
) {
    if area.is_empty() {
        return;
    }
    let tab = app.file_tab(pane);
    let entry = &tab.entries[tab.visible[index]];
    let base = row_style(app, pane, index, palette);
    let [r, g, b] = palette.tile_detail(base.bg.unwrap_or(palette.color("background")));
    let columns = layout.details_columns;
    let details = area
        .height
        .saturating_sub(u16::from(tab.filtered()))
        .min(layout.detail_lines);
    let mut lines = Vec::with_capacity(3);
    if details > 0 {
        // Prefer a single full-size date and size over two shrunken lines in
        // a short window. If they cannot fit together, keep both values.
        let room = u32::from(area.height) * u32::from(layout.base);
        let wanted =
            u32::from(details + u16::from(tab.filtered())) * u32::from(layout.details_size);
        let rows = if room < wanted { 1 } else { details };
        lines.extend(
            tile_details(app, pane, entry, columns, rows)
                .into_iter()
                .take(details.into())
                .filter(|text| !text.is_empty()),
        );
    }
    if tab.filtered() {
        lines.push(location_label(app, pane, entry));
    }
    for line in &mut lines {
        if line.width() > columns {
            *line = shorten_name(line, columns);
        }
    }
    let style = base.fg(ratatui::style::Color::Rgb(r, g, b));
    if app.icon_backend == crate::icons::IconBackend::Gui {
        app.tile_captions.push(crate::view::TileCaption {
            area,
            lines,
            style,
            font_size: layout.details_size,
        });
    } else {
        for (i, label) in lines.iter().enumerate() {
            let row = Rect::new(area.x, area.y + i as u16, area.width, 1);
            frame.render_widget(Paragraph::new(label.as_str()).centered().style(style), row);
        }
    }
}

fn tile_symbol(directory: bool, area: Rect) -> &'static str {
    match (directory, area.height, area.width) {
        (true, 6.., 16..) => concat!(
            "╭────╮        \n",
            "│    ╰───────╮\n",
            "├────────────┤\n",
            "│   ──────   │\n",
            "│            │\n",
            "╰────────────╯",
        ),
        (false, 6.., 12..) => concat!(
            "╭──────┐  \n",
            "│      └─╮\n",
            "│        │\n",
            "│  ────  │\n",
            "│  ───   │\n",
            "╰────────╯",
        ),
        (true, 4.., 12..) => "╭───╮     \n├───┴────╮\n│        │\n╰────────╯",
        (false, 4.., 9..) => " ┌─────┐ \n │ ─── │ \n │ ──  │ \n └─────┘ ",
        (true, 2.., 9..) => " ▄▄▄     \n ███████ ",
        (false, 2.., 8..) => " ┌────┐ \n │ ≡≡ │ ",
        (true, _, _) => "▣",
        (false, _, _) => "▤",
    }
}

fn draw_tile(
    app: &mut App,
    frame: &mut Frame,
    rect: Rect,
    pane: usize,
    index: usize,
    layout: TileLayout,
    palette: Palette,
) {
    if rect.is_empty() {
        return;
    }
    let filtered = app.file_tab(pane).filtered();
    if rect.height < 3 || (filtered && rect.height < 4) {
        draw_name_row(
            app,
            frame,
            Rect::new(rect.x, rect.y, rect.width, 1),
            pane,
            index,
            palette,
            false,
        );
        if rect.height > 1 {
            let info = Rect::new(rect.x, rect.y + 1, rect.width, rect.height - 1);
            frame.render_widget(
                Block::default().style(row_style(app, pane, index, palette)),
                info,
            );
            tile_caption(app, frame, pane, index, info, layout, palette);
            hit(app, info, Target::Entry { pane, index });
        }
        return;
    }
    let entry = &app.file_tab(pane).entries[app.file_tab(pane).visible[index]];
    let decoration = app.folder_decoration(entry);
    let symbol = decoration.and_then(|d| d.style.symbol());
    let color = folder_color(decoration, palette);
    let renaming = app.renaming(pane, &entry.path);
    let selected = app.file_tab(pane).selected == index && !app.file_tab(pane).explicit_selection;
    let marked = app.file_tab(pane).marked.contains(&entry.path);
    let base = row_style(app, pane, index, palette);
    frame.render_widget(Block::default().style(base), rect);
    let icon_style = base.fg(if entry.directory {
        color
    } else {
        palette.color("folder_path")
    });
    // At the bottom of a group only a partial tile may remain. Keep room
    // for the icon, filename and, when filtered, the containing directory.
    let name_rows = layout
        .name_size
        .div_ceil(layout.base)
        .min(rect.height - 2 - u16::from(filtered));
    let lines = layout.detail_lines + u16::from(filtered);
    let detail_rows = (layout.details_size * lines)
        .div_ceil(layout.base)
        .max(lines)
        .min(rect.height - name_rows - 1);
    let gap = u16::from(layout.gap && rect.height >= name_rows + detail_rows + 3);
    let icon_area = Rect::new(
        rect.x,
        rect.y,
        rect.width,
        rect.height - name_rows - detail_rows - gap,
    );
    let slot = if symbol.is_none()
        && !icon_area.is_empty()
        && app.icon_backend.supports_images()
        && app.settings.appearance.icon_mode == crate::preferences::IconMode::Images
    {
        let width = icon_area.width.saturating_sub(6).min(4 * icon_area.height);
        Some(image_slot(
            entry,
            app.file_tab(pane).request,
            decoration,
            Rect::new(
                icon_area.x + (icon_area.width - width) / 2,
                icon_area.y,
                width,
                icon_area.height,
            ),
            palette,
        ))
    } else {
        let icon = symbol.unwrap_or_else(|| tile_symbol(entry.directory, icon_area));
        let lines = icon.lines().count() as u16;
        let inset = icon_area.height.saturating_sub(lines) / 2;
        frame.render_widget(
            Paragraph::new(icon)
                .alignment(Alignment::Center)
                .style(icon_style),
            Rect {
                y: icon_area.y + inset,
                height: icon_area.height - inset,
                ..icon_area
            },
        );
        None
    };
    let mut rename_area = None;
    if rect.height > 0 && rect.width > 2 {
        let prefix = if marked { "● " } else { "" };
        let label_width = rect.width - 2;
        let scaled = layout.name_size != layout.base && !renaming;
        let capacity = if scaled {
            (u32::from(label_width) * u32::from(layout.base) / u32::from(layout.name_size)) as u16
        } else {
            label_width
        };
        let tag = if !renaming {
            folder_tag(decoration, capacity)
        } else {
            String::new()
        };
        let suffix = name_suffix(
            app,
            pane,
            entry,
            capacity.saturating_sub((tag.width() + prefix.width()) as u16),
            false,
        );
        let name_width = usize::from(capacity).saturating_sub(prefix.width() + suffix.width());
        let row = Rect::new(rect.x + 1, rect.y + icon_area.height, label_width, 1);
        if renaming && let Some(crate::app::Dialog::Edit { text, .. }) = &app.dialog {
            // Use the same centered origin as the ordinary label. Reserve
            // a cell for the caret, and retain the mark/link decorations.
            let width = crate::text_edit::width(text);
            let padding = name_width.saturating_sub(width) / 2;
            let x = row.x + padding as u16;
            frame.render_widget(
                Paragraph::new(prefix).style(base),
                Rect::new(x, row.y, prefix.width() as u16, 1),
            );
            let field = Rect::new(
                x + prefix.width() as u16,
                row.y,
                (width + 1).min(name_width.saturating_sub(padding)) as u16,
                1,
            );
            let suffix_x = (field.x + width.min(name_width) as u16)
                .min(row.right().saturating_sub(suffix.width() as u16));
            frame.render_widget(
                Paragraph::new(suffix.as_str()).style(base),
                Rect::new(suffix_x, row.y, suffix.width() as u16, 1),
            );
            rename_area = Some(field);
        } else {
            let label = format!(
                "{prefix}{}{suffix}{tag}",
                shorten_name(
                    app.entry_name(pane, entry),
                    name_width.saturating_sub(tag.width())
                )
            );
            let style = if decoration.and_then(|d| d.style.color).is_some() {
                base.fg(color)
            } else {
                base
            };
            let style = typeahead_style(app, pane, index, style).add_modifier(Modifier::BOLD);
            if scaled {
                app.tile_captions.push(crate::view::TileCaption {
                    area: Rect {
                        height: name_rows,
                        ..row
                    },
                    lines: vec![label],
                    style,
                    font_size: layout.name_size,
                });
            } else {
                frame.render_widget(Paragraph::new(label).centered().style(style), row);
            }
        }
    }
    let info = Rect::new(
        rect.x + 1,
        icon_area.bottom() + name_rows,
        rect.width.saturating_sub(2),
        detail_rows,
    );
    tile_caption(app, frame, pane, index, info, layout, palette);
    if rename_area.is_some() {
        app.rename_area = rename_area;
    }
    if layout.sample {
        app.icon_slots.extend(slot.map(|mut slot| {
            if app.file_tab(pane).archive.is_some() {
                slot.source = None;
            }
            slot
        }));
        return;
    }
    app.icon_slots.extend(slot);
    hit(app, rect, Target::Entry { pane, index });
    if rect.height > 1 && rect.width > 2 {
        hit(
            app,
            Rect::new(rect.x, rect.y + 1, 1, rect.height - 1),
            Target::EntryBackground,
        );
        hit(
            app,
            Rect::new(rect.right() - 1, rect.y + 1, 1, rect.height - 1),
            Target::EntryBackground,
        );
    }
    if gap > 0 {
        hit(
            app,
            Rect::new(rect.x, rect.bottom() - 1, rect.width, 1),
            Target::EntryBackground,
        );
    }
    let mark_area = Rect::new(rect.right().saturating_sub(3), rect.y, 3.min(rect.width), 1);
    frame.render_widget(
        Paragraph::new(if marked { "[●]" } else { "[ ]" }).style(if marked || selected {
            base
        } else {
            let [r, g, b] = palette.tile_detail(palette.color("background"));
            base.fg(ratatui::style::Color::Rgb(r, g, b))
        }),
        mark_area,
    );
    hit(app, mark_area, Target::EntryMark { pane, index });
}

fn folder_tag(decoration: Option<&crate::folder_style::Decoration>, width: u16) -> String {
    decoration
        .map(|d| d.style.tag.as_str())
        .filter(|tag| !tag.is_empty() && width >= 8)
        .map(|tag| format!(" #{}", shorten_name(tag, usize::from(width / 2) - 2)))
        .unwrap_or_default()
}

fn folder_color(
    decoration: Option<&crate::folder_style::Decoration>,
    palette: Palette,
) -> ratatui::style::Color {
    decoration.and_then(|d| d.style.color).map_or_else(
        || palette.color("folder_icon"),
        |[r, g, b]| ratatui::style::Color::Rgb(r, g, b),
    )
}

fn row_style(app: &App, pane: usize, index: usize, palette: Palette) -> Style {
    let tab = app.file_tab(pane);
    let entry = &tab.entries[tab.visible[index]];
    if (tab.selected == index && !tab.explicit_selection) || tab.marked.contains(&entry.path) {
        palette.selection()
    } else {
        palette.text()
    }
}
fn row_height(app: &App, pane: usize, available: u16) -> usize {
    (app.settings.file_zoom[pane].row_height() - 1 + app.file_tab(pane).entry_height())
        .min(usize::from(available))
        .max(1)
}

// The last line of a filtered entry belongs to its path. Everything above
// it is the selectable row, including padding around the icon and filename.
fn row_body(
    app: &mut App,
    frame: &mut Frame,
    rect: Rect,
    pane: usize,
    index: usize,
    palette: Palette,
) -> Rect {
    if app.file_tab(pane).filtered() && rect.height > 1 {
        draw_location(
            app,
            frame,
            Rect::new(rect.x, rect.bottom() - 1, rect.width, 1),
            pane,
            index,
            palette,
        );
        Rect {
            height: rect.height - 1,
            ..rect
        }
    } else {
        rect
    }
}

fn tree_fields(width: u16) -> [(crate::columns::Column, Constraint); 4] {
    use crate::columns::Column;
    [
        (Column::Name, Constraint::Min(12)),
        (Column::Size, Constraint::Length(10)),
        (
            Column::Kind,
            Constraint::Length(if width > 65 { 12 } else { 0 }),
        ),
        (
            Column::Modified,
            Constraint::Length(if width > 85 { 15 } else { 0 }),
        ),
    ]
}

fn fixed_header(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    pane: usize,
    column: crate::columns::Column,
    palette: Palette,
) {
    use crate::columns::Column;
    if area.is_empty() {
        return;
    }
    let trash = app.trash_in(pane);
    let enabled = !trash || matches!(column, Column::Name | Column::Modified);
    let label = match column {
        Column::Name => " Имя",
        Column::Modified if trash => "Удален",
        Column::Modified => "Изменен",
        _ => column.label(),
    };
    let (active, descending) = app.file_tab(pane).sort.field();
    let marker = if active != column {
        ""
    } else if descending {
        " ↓"
    } else {
        " ↑"
    };
    frame.render_widget(
        Paragraph::new(format!("{label}{marker}")).style(if active == column {
            palette.accent()
        } else {
            palette.muted()
        }),
        area,
    );
    if enabled {
        sort_hit(app, area, pane, crate::app::SortControl::Column(column));
    }
}

fn column_range(tab: &crate::model::Tab) -> (usize, usize) {
    let stride = tab.column_rows.max(1);
    tab.group_view.as_ref().map_or_else(
        || (tab.offset / stride, tab.visible.len().div_ceil(stride)),
        |view| (view.offset, view.total),
    )
}

fn name_headers(app: &mut App, frame: &mut Frame, area: Rect, pane: usize, palette: Palette) {
    let tab = app.file_tab(pane);
    let columns = tab.columns.max(1);
    let (first, count) = column_range(tab);
    for i in 0..count.saturating_sub(first).clamp(1, columns) {
        let x = area.x + (i * usize::from(area.width) / columns) as u16;
        let right = area.x + ((i + 1) * usize::from(area.width) / columns) as u16;
        fixed_header(
            app,
            frame,
            Rect::new(x, area.y, right - x, 1),
            pane,
            crate::columns::Column::Name,
            palette,
        );
    }
}

fn columns(app: &mut App, frame: &mut Frame, area: Rect, pane: usize, palette: Palette) {
    let entry_height = row_height(app, pane, area.height.saturating_sub(1));
    let rows = (usize::from(area.height.saturating_sub(1)) / entry_height).max(1);
    let cols = usize::from(app.settings.view_columns)
        .min(usize::from(area.width) / 12)
        .max(1);
    let tab = app.file_tab_mut(pane);
    tab.columns = cols;
    tab.column_rows = rows;
    tab.page_size = rows * cols;
    let total = tab.visible.len().div_ceil(rows);
    let mut first = tab.offset / rows;
    if tab.follow_selection {
        let selected = tab.selected / rows;
        if selected < first {
            first = selected;
        }
        if selected >= first + cols {
            first = selected + 1 - cols;
        }
    }
    first = first.min(total.saturating_sub(cols));
    tab.offset = first * rows;
    let start = tab.offset;
    let len = tab.visible.len();
    name_headers(app, frame, area, pane, palette);
    if area.height <= 1 {
        return;
    }
    for index in start..(start + rows * cols).min(len) {
        let local = index - start;
        let col = local / rows;
        let row = local % rows;
        let x = area.x + (col * usize::from(area.width) / cols) as u16;
        let right = area.x + ((col + 1) * usize::from(area.width) / cols) as u16;
        let r = Rect::new(
            x,
            area.y + 1 + (row * entry_height) as u16,
            right - x,
            entry_height as u16,
        );
        let body = row_body(app, frame, r, pane, index, palette);
        draw_name_row(app, frame, body, pane, index, palette, false);
    }
}
/// One row owns its name, icon, mark and optional expansion control in every backend.
fn draw_name_row(
    app: &mut App,
    frame: &mut Frame,
    rect: Rect,
    pane: usize,
    index: usize,
    palette: Palette,
    tree: bool,
) {
    let tab = app.file_tab(pane);
    let entry = &tab.entries[tab.visible[index]];
    let style = row_style(app, pane, index, palette);
    let marked = tab.marked.contains(&entry.path);
    let decoration = app.folder_decoration(entry);
    let color = folder_color(decoration, palette);
    let symbol = decoration.and_then(|d| d.style.symbol());
    let images = rect.width >= 10
        && symbol.is_none()
        && app.icon_backend.supports_images()
        && app.settings.appearance.icon_mode == crate::preferences::IconMode::Images;
    let depth = if tree {
        entry
            .path
            .strip_prefix(&tab.cwd)
            .map_or(0, |p| p.components().count().saturating_sub(1))
    } else {
        0
    };
    let indent = (depth.saturating_mul(2))
        .min(usize::from(rect.width.saturating_sub(16)))
        .min(32) as u16;
    let mark_width = if rect.width >= 6 { 3 } else { 1 };
    let label_y = rect.y + rect.height.saturating_sub(1) / 2;
    let toggle_x = rect.x + mark_width + indent;
    let has_icon = images || (rect.width >= 8 && symbol.is_some());
    let before_icon = mark_width + indent + if tree { 2 } else { 0 };
    let icon_width = if has_icon {
        (2 * rect.height)
            .min(rect.width.saturating_sub(before_icon + 4))
            .max(2)
    } else {
        0
    };
    let prefix = before_icon + icon_width + u16::from(has_icon);
    let field = Rect::new(
        rect.x + prefix.min(rect.width),
        label_y,
        rect.width.saturating_sub(prefix + 1),
        1,
    );
    let status = tab.tree.as_ref().and_then(|t| t.branches.get(&entry.path));
    let arrow = if !entry.directory || entry.symlink {
        "  "
    } else if status.is_some_and(|b| b.loading) {
        "… "
    } else if status.is_some_and(|b| b.error.is_some()) {
        "! "
    } else if status.is_some() {
        "↓ "
    } else {
        "→ "
    };
    let path = entry.path.clone();
    let toggle = (tree && !app.trash_in(pane) && entry.directory && !entry.symlink).then(|| {
        Target::TreeToggle {
            owner: crate::app::PathOwner::current(app, pane),
            request: tab.request,
            revision: tab.tree.as_ref().map_or(0, |t| t.revision),
            path: path.clone(),
        }
    });
    let name = app.entry_name(pane, entry);
    let name_only = match app.settings.view_mode() {
        crate::view::ViewMode::Tree => false,
        crate::view::ViewMode::List => !app
            .settings
            .list_columns
            .columns
            .iter()
            .any(|s| s.column == crate::columns::Column::Size),
        _ => true,
    };
    frame.render_widget(Block::default().style(style), rect);
    frame.render_widget(
        Paragraph::new(if mark_width == 1 {
            if marked { "●" } else { "□" }
        } else if marked {
            " ● "
        } else {
            " □ "
        })
        .style(style),
        Rect::new(rect.x, label_y, mark_width.min(rect.width), 1),
    );
    if tree {
        frame.render_widget(
            Paragraph::new(arrow).style(style.fg(palette.color("active"))),
            Rect::new(toggle_x, label_y, 2, 1),
        );
    }
    if depth.saturating_mul(2) > usize::from(indent) && indent > 0 {
        frame.render_widget(
            Paragraph::new("…").style(palette.muted()),
            Rect::new(rect.x + 3, label_y, 1, 1),
        );
    }
    let tag = if app.renaming(pane, &path) {
        String::new()
    } else {
        folder_tag(decoration, field.width)
    };
    let suffix = name_suffix(
        app,
        pane,
        entry,
        field.width.saturating_sub(tag.width() as u16),
        name_only,
    );
    if has_icon && let Some(symbol) = symbol {
        frame.render_widget(
            Paragraph::new(symbol).style(style.fg(color)),
            Rect::new(rect.x + before_icon, label_y, icon_width, 1),
        );
    }
    frame.render_widget(
        Paragraph::new(format!(
            "{}{suffix}{tag}",
            shorten_name(
                name,
                usize::from(field.width).saturating_sub(suffix.width() + tag.width())
            )
        ))
        .style(typeahead_style(
            app,
            pane,
            index,
            if entry.directory {
                style.fg(color)
            } else {
                style
            },
        )),
        field,
    );
    let slot = images.then(|| {
        image_slot(
            entry,
            tab.request,
            decoration,
            Rect::new(rect.x + before_icon, rect.y, icon_width, rect.height),
            palette,
        )
    });
    if app.renaming(pane, &path) {
        app.rename_area = Some(field);
    }
    app.icon_slots.extend(slot);
    hit(app, rect, Target::Entry { pane, index });
    hit(
        app,
        Rect::new(rect.right() - 1, rect.y, 1, rect.height),
        Target::EntryBackground,
    );
    hit(
        app,
        Rect::new(rect.x, rect.y, mark_width.min(rect.width), rect.height),
        Target::EntryMark { pane, index },
    );
    if let Some(target) = toggle {
        hit(app, Rect::new(toggle_x, rect.y, 2, rect.height), target);
    }
}
fn list(app: &mut App, frame: &mut Frame, area: Rect, pane: usize, palette: Palette) {
    let entry_height = row_height(app, pane, area.height.saturating_sub(1));
    let rows = usize::from(area.height.saturating_sub(1)) / entry_height;
    if rows == 0 {
        return;
    }
    let tab = app.file_tab_mut(pane);
    tab.columns = 1;
    tab.column_rows = 0;
    tab.page_size = rows;
    if tab.follow_selection {
        if tab.selected < tab.offset {
            tab.offset = tab.selected;
        }
        if tab.selected >= tab.offset + rows {
            tab.offset = tab.selected + 1 - rows;
        }
    }
    tab.offset = tab.offset.min(tab.visible.len().saturating_sub(rows));
    let start = tab.offset;
    let end = (start + rows).min(tab.visible.len());
    let rows: Vec<_> = (start..end)
        .map(|i| (i, area.y + 1 + ((i - start) * entry_height) as u16))
        .collect();
    table_rows(app, frame, area, pane, palette, &rows, entry_height);
}

fn table_rows(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    pane: usize,
    palette: Palette,
    rows: &[(usize, u16)],
    entry_height: usize,
) {
    let bodies: Vec<_> = rows
        .iter()
        .map(|&(index, y)| {
            let rect = Rect::new(
                area.x,
                y,
                area.width,
                (entry_height as u16).min(area.bottom().saturating_sub(y)),
            );
            (index, row_body(app, frame, rect, pane, index, palette))
        })
        .collect();
    if app.settings.view_mode() == crate::view::ViewMode::List {
        detail_list(app, frame, area, pane, palette, &bodies);
        return;
    }
    let fields = tree_fields(area.width);
    let widths = fields.map(|(_, width)| width);
    let header = Layout::horizontal(widths)
        .spacing(1)
        .split(Rect::new(area.x, area.y, area.width, 1));
    let name_width = header[0].width;
    for (r, (column, _)) in header.iter().zip(fields) {
        fixed_header(app, frame, *r, pane, column, palette);
    }
    let tree = !app.trash_in(pane) && !app.file_tab(pane).filtered();
    for (index, body) in bodies {
        let tab = app.file_tab(pane);
        let entry = &tab.entries[tab.visible[index]];
        let style = row_style(app, pane, index, palette);
        frame.render_widget(Block::default().style(style), body);
        frame.render_widget(
            Table::new(
                [Row::new(vec![
                    String::new(),
                    size_text(app, pane, entry),
                    fs::kind(entry).into(),
                    fs::date(entry.modified),
                ])
                .style(style)],
                widths,
            )
            .column_spacing(1),
            Rect::new(body.x, body.y + (body.height - 1) / 2, body.width, 1),
        );
        hit(app, body, Target::Entry { pane, index });
        draw_name_row(
            app,
            frame,
            Rect {
                width: name_width,
                ..body
            },
            pane,
            index,
            palette,
            tree,
        );
        hit(
            app,
            Rect::new(body.right() - 1, body.y, 1, body.height),
            Target::EntryBackground,
        );
    }
}

fn detail_list(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    pane: usize,
    palette: Palette,
    rows: &[(usize, Rect)],
) {
    use crate::columns::Column;
    let header = Rect::new(area.x, area.y, area.width, 1);
    app.set_column_header(pane, header);
    let context = app.column_owner(pane, header);
    let specs = app.settings.list_columns.columns.clone();
    let widths = app.settings.list_columns.widths(area.width);
    let sort = app.file_tab(pane).sort.field();
    let mut x = area.x;
    for (spec, width) in specs.iter().zip(widths) {
        let r = Rect::new(x, area.y, width, 1);
        x += width;
        if width == 0 {
            continue;
        }
        let label = spec.column.sort_label(app.trash_in(pane));
        let title = format!(
            "{}{}{}",
            label,
            if sort.0 == spec.column {
                if sort.1 { " ↓" } else { " ↑" }
            } else {
                ""
            },
            if spec.manual { " *" } else { "" }
        );
        frame.render_widget(
            Paragraph::new(shorten_name(&title, usize::from(width.saturating_sub(1))))
                .style(palette.muted()),
            r,
        );
        hit(
            app,
            r,
            Target::ColumnHeader {
                context: context.clone(),
                column: spec.column,
            },
        );
        let edge = Rect::new(r.right() - 1, r.y, 1, 1);
        frame.render_widget(Paragraph::new("│").style(palette.accent()), edge);
        hit(
            app,
            edge,
            Target::ColumnBoundary {
                context: context.clone(),
                column: spec.column,
            },
        );
        for &(index, body) in rows {
            let cell = Rect::new(r.x, body.y, width, body.height);
            let label_y = body.y + (body.height - 1) / 2;
            if spec.column == Column::Name {
                draw_name_row(app, frame, cell, pane, index, palette, false);
            } else {
                let tab = app.file_tab(pane);
                let entry = &tab.entries[tab.visible[index]];
                let style = row_style(app, pane, index, palette);
                let value = if spec.column == Column::Size {
                    size_text(app, pane, entry)
                } else {
                    spec.column.text(entry)
                };
                frame.render_widget(Block::default().style(style), cell);
                frame.render_widget(
                    Paragraph::new(shorten_name(&value, usize::from(width.saturating_sub(1))))
                        .style(style),
                    Rect::new(cell.x, label_y, width, 1),
                );
                hit(app, cell, Target::Entry { pane, index });
            }
            frame.render_widget(
                Paragraph::new("│").style(palette.muted()),
                Rect::new(cell.right() - 1, label_y, 1, 1),
            );
        }
    }
    // Ordinary row hits keep metadata cells usable for selection, opening and drag.
    for &(_, body) in rows {
        hit(
            app,
            Rect::new(area.right() - 1, body.y, 1, body.height),
            Target::EntryBackground,
        );
    }
}

fn typeahead_style(app: &App, pane: usize, index: usize, style: Style) -> Style {
    if pane == app.active
        && app.file_tab(pane).selected == index
        && app.typeahead().is_some_and(|s| s.matched)
    {
        style.add_modifier(Modifier::BOLD | Modifier::UNDERLINED)
    } else {
        style
    }
}

fn grouped(app: &mut App, frame: &mut Frame, area: Rect, pane: usize, palette: Palette) {
    use crate::view::ViewMode;
    let mode = app.settings.view_mode();
    let compact_columns =
        mode == ViewMode::Columns && app.file_tab(pane).filtered() && area.height < 4;
    let content = if mode == ViewMode::Icons || compact_columns {
        area
    } else {
        Rect::new(
            area.x,
            area.y + 1,
            area.width,
            area.height.saturating_sub(1),
        )
    };
    app.set_file_area(pane, content);
    if content.is_empty() {
        return;
    }
    let tiles = (mode == ViewMode::Icons).then(|| {
        TileLayout::new(
            app,
            pane,
            Rect {
                height: content.height.saturating_sub(1),
                ..content
            },
        )
    });
    let columns = match mode {
        ViewMode::Icons => tiles.unwrap().columns,
        ViewMode::Columns => usize::from(app.settings.view_columns)
            .min(usize::from(area.width) / 12)
            .max(1),
        _ => 1,
    };
    let entry_height = if let Some(layout) = tiles {
        layout.height
    } else {
        row_height(
            app,
            pane,
            content
                .height
                .saturating_sub(u16::from(mode == ViewMode::Columns)),
        )
    };
    let tab = app.file_tab_mut(pane);
    let changed = tab.group_view.as_ref().is_none_or(|v| {
        v.mode != mode
            || v.width != content.width
            || v.height != content.height
            || v.columns != columns
            || v.entry_height != entry_height
    });
    if changed {
        let mut v = crate::grouping::Viewport::new_with_item_height(
            &tab.groups,
            mode,
            content.width,
            content.height,
            columns,
            entry_height,
        );
        if !tab.follow_selection {
            v.anchor(tab.offset);
        }
        tab.group_view = Some(v);
    }
    tab.columns = columns;
    tab.column_rows = if mode == ViewMode::Columns {
        (usize::from(content.height.saturating_sub(1)) / entry_height).max(1)
    } else {
        0
    };
    tab.page_size = match mode {
        ViewMode::Icons => columns * (usize::from(content.height) / entry_height).max(1),
        ViewMode::Columns => columns * tab.column_rows,
        _ => (usize::from(content.height) / entry_height).max(1),
    };
    let view = tab.group_view.as_mut().unwrap();
    if tab.follow_selection {
        view.follow(tab.selected);
    }
    tab.offset = view.first();
    let items = view.items();
    let headings = view
        .headers()
        .into_iter()
        .map(|(g, x, y)| (tab.groups[g].label.clone(), tab.groups[g].count, x, y))
        .collect::<Vec<_>>();
    let rows: Vec<_> = items
        .iter()
        .map(|&(i, _, y)| (i, content.y + y as u16))
        .collect();
    if matches!(mode, ViewMode::List | ViewMode::Tree) {
        table_rows(app, frame, area, pane, palette, &rows, entry_height);
    } else {
        if mode == ViewMode::Columns && !compact_columns {
            name_headers(app, frame, area, pane, palette);
        }
        for (index, col, row) in items {
            let left = content.x + (col * usize::from(content.width) / columns) as u16;
            let right = content.x + ((col + 1) * usize::from(content.width) / columns) as u16;
            let r = Rect::new(
                left,
                content.y + row as u16,
                right - left,
                (entry_height as u16).min(content.height.saturating_sub(row as u16)),
            );
            if let Some(layout) = tiles {
                draw_tile(app, frame, r, pane, index, layout, palette);
            } else {
                let body = row_body(app, frame, r, pane, index, palette);
                draw_name_row(app, frame, body, pane, index, palette, false);
            }
        }
    }
    for (label, count, col, row) in headings {
        let r = if mode == ViewMode::Columns {
            let x = content.x + (col * usize::from(content.width) / columns) as u16;
            let right = content.x + ((col + 1) * usize::from(content.width) / columns) as u16;
            Rect::new(x, content.y + row as u16, right - x, 1)
        } else {
            Rect::new(content.x, content.y + row as u16, content.width, 1)
        };
        let counted = format!("{label} · {count}");
        let budget = usize::from(r.width.saturating_sub(3));
        let label = shorten_name(
            if counted.width() <= budget {
                &counted
            } else {
                &label
            },
            budget,
        );
        let line = format!(
            " {label} {}",
            "─".repeat(usize::from(r.width).saturating_sub(label.width() + 2))
        );
        frame.render_widget(
            Paragraph::new(line).style(palette.accent().add_modifier(Modifier::BOLD)),
            r,
        );
        hit(app, r, Target::EntryBackground);
    }
}

fn location_label(app: &App, pane: usize, entry: &fs::Entry) -> String {
    let root = &app.file_tab(pane).cwd;
    let parent = entry.path.parent().unwrap_or(root);
    let path = parent
        .strip_prefix(root)
        .ok()
        .map(|p| {
            root.file_name()
                .map_or_else(|| std::path::PathBuf::from("/"), std::path::PathBuf::from)
                .join(p)
        })
        .unwrap_or_else(|| parent.to_path_buf());
    fs::clean(&path.to_string_lossy())
}
fn draw_location(
    app: &mut App,
    frame: &mut Frame,
    r: Rect,
    pane: usize,
    index: usize,
    palette: Palette,
) {
    let e = &app.file_tab(pane).entries[app.file_tab(pane).visible[index]];
    let label = location_label(app, pane, e);
    let base = row_style(app, pane, index, palette).fg(palette.color("folder_path"));
    frame.render_widget(Block::default().style(base), r);
    frame.render_widget(
        Paragraph::new(format!(
            "  {}",
            shorten_name(&label, usize::from(r.width.saturating_sub(2)))
        ))
        .style(base),
        r,
    );
    hit(app, r, Target::Entry { pane, index });
}
