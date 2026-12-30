mod batch;
mod clipboard;
mod columns;
mod commands;
mod conflicts;
mod details;
mod devices;
mod dialogs;
mod extensions;
mod field_menu;
mod files;
mod filtering;
mod folder_size;
mod menu;
mod network;
mod operations;
mod palette;
mod panels;
mod path;
mod places;
mod selection;
mod settings;
mod storage;
mod terminal;
mod text_edit;
pub mod theme;
mod trash;
mod views;

use crate::{
    app::{App, Target},
    fs,
    input::Action,
};
use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};
use theme::Palette;
use unicode_width::UnicodeWidthStr;

pub fn panel(palette: Palette, title: impl Into<Line<'static>>, focused: bool) -> Block<'static> {
    use crate::preferences::{BorderWeight, Corners};
    Block::default()
        .borders(if palette.borders == BorderWeight::None {
            Borders::NONE
        } else {
            Borders::ALL
        })
        .border_type(match palette.borders {
            BorderWeight::Double => BorderType::Double,
            BorderWeight::Thick => BorderType::Thick,
            _ if palette.corners == Corners::Rounded => BorderType::Rounded,
            _ => BorderType::Plain,
        })
        .border_style(palette.text().fg(palette.color(if focused {
            "active"
        } else {
            "inactive_panel_border"
        })))
        .title(title)
        .title_style(palette.accent())
        .style(palette.text())
}
pub fn hit(app: &mut App, rect: Rect, target: Target) {
    if !rect.is_empty() {
        app.hits.push((rect, target));
    }
}
/// A popup can cover a caption without touching the image above it.
/// Remove each intersecting overlay before compositing the final frame.
fn cover_tiles(app: &mut App, area: Rect) {
    app.icon_slots.retain(|s| !s.area.intersects(area));
    app.tile_captions.retain(|s| !s.area.intersects(area));
    if app
        .preview_slot
        .as_ref()
        .is_some_and(|s| s.area.intersects(area))
    {
        app.preview_slot = None;
    }
}
/// Equal cells with a single inert gutter. The same rectangles drive labels and input.
fn cells<const N: usize>(row: Rect) -> [Rect; N] {
    let width = usize::from(row.width) + 1;
    std::array::from_fn(|i| {
        let start = i * width / N;
        let end = (i + 1) * width / N;
        Rect::new(
            row.x + start as u16,
            row.y,
            end.saturating_sub(start + 1) as u16,
            1,
        )
    })
}

fn button(
    app: &mut App,
    frame: &mut Frame,
    rect: Rect,
    label: &str,
    target: Target,
    style: ratatui::style::Style,
) {
    frame.render_widget(
        Paragraph::new(files::shorten_name(label, rect.width.into()))
            .centered()
            .style(style),
        rect,
    );
    hit(app, rect, target);
}
pub fn render(app: &mut App, frame: &mut Frame) {
    app.validate_editor();
    app.rename_area = None;
    app.terminal.area = Rect::default();
    app.icon_slots.clear();
    app.tile_captions.clear();
    app.preview_slot = None;
    let palette = Palette::new(&app.settings);
    render_content(app, frame, palette);
    clipboard::path_hint(app, frame, palette);
    app.update_visible_folder_sizes();
    app.validate_marquee();
    app.validate_file_drag();
    app.validate_column_drag();
    app.refresh_external_hover();
    // Use the same topmost hit region as clicking. Modal rendering has already
    // replaced background hits, so a covered control can never receive hover.
    if let Some(area) = app.hovered_area() {
        let area = area.intersection(frame.area());
        let buffer = frame.buffer_mut();
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &mut buffer[(x, y)];
                cell.bg = palette.hover_background(cell.bg);
            }
        }
    }
    selection::render(app, frame, palette);
    if let Some(feedback) = app.drag_feedback()
        && let Some(area) = feedback.area
    {
        let area = area.intersection(frame.area());
        for y in area.top()..area.bottom() {
            for x in area.left()..area.right() {
                let cell = &mut frame.buffer_mut()[(x, y)];
                cell.bg = palette.hover_background(cell.bg);
            }
        }
        if app.icon_backend != crate::icons::IconBackend::Gui && area.height >= 3 && area.width >= 3
        {
            frame.render_widget(
                Block::default()
                    .borders(Borders::ALL)
                    .border_style(palette.accent()),
                area,
            );
        }
    }
    app.thumbnails.update(
        &mut app.icon_slots,
        app.settings.appearance.thumbnails
            && app.icon_backend.supports_images()
            && app.settings.appearance.icon_mode == crate::preferences::IconMode::Images,
    );
    for slot in &mut app.icon_slots {
        if let ratatui::style::Color::Rgb(r, g, b) =
            frame.buffer_mut()[(slot.area.x, slot.area.y)].bg
        {
            slot.background = [r, g, b];
        }
    }
}
fn render_content(app: &mut App, frame: &mut Frame, palette: Palette) {
    app.hits.clear();
    app.column_headers = [Rect::default(); 2];
    app.preview_area = Rect::default();
    app.pane_areas = [Rect::default(); 2];
    app.file_areas = [Rect::default(); 2];
    app.drop_regions.clear();
    app.bookmark_drop_area = Rect::default();
    app.clipboard_view.area = Rect::default();
    if matches!(app.dialog, Some(crate::app::Dialog::Conflict(_))) {
        conflicts::render(app, frame, palette);
        return;
    }
    if matches!(app.dialog, Some(crate::app::Dialog::Operations)) {
        operations::render(app, frame, palette);
        return;
    }
    if matches!(
        app.dialog,
        Some(crate::app::Dialog::HistoryStorage | crate::app::Dialog::CleanupHistory(_))
    ) {
        storage::render(app, frame, palette);
        dialogs::render(app, frame, palette);
        return;
    }
    let settings = match &app.dialog {
        Some(crate::app::Dialog::Settings | crate::app::Dialog::CaptureBinding { .. }) => true,
        Some(crate::app::Dialog::Edit {
            kind: crate::app::EditKind::Setting(edit),
            ..
        }) => !matches!(edit, crate::app::SettingsEdit::TileSize(_, Some(_))),
        _ => false,
    };
    if settings {
        settings::render(app, frame, palette);
        dialogs::render(app, frame, palette);
        return;
    }
    let area = frame.area();
    frame.render_widget(Block::default().style(palette.text()), area);
    if area.width < 34 || area.height < 14 {
        frame.render_widget(
            Paragraph::new(format!(
                "Basalgrim\nУвеличьте окно до 34 × 14\n{} — выход",
                app.settings.shortcut(Action::Quit)
            ))
            .style(palette.accent()),
            area,
        );
        if area.width >= 12 && area.height >= 4 {
            let menu = Rect::new(area.x + 1, area.y + 3, 10, 1);
            frame.render_widget(Paragraph::new(" Действия ").style(palette.accent()), menu);
            hit(app, menu, Target::Action(Action::Commands));
        }
        dialogs::render(app, frame, palette);
        return;
    }
    if app.terminal.visible && (app.terminal.expanded || area.height < 30) {
        terminal::render(app, frame, area, palette);
        dialogs::render(app, frame, palette);
        return;
    }
    let compact = area.height < 20;
    let commands = toolbar_commands(app, area.width);
    let toolbar_height = toolbar_rows(area.width, &commands) + 2;
    let shortcuts = footer_commands(app, compact);
    let footer_labels = shortcuts
        .iter()
        .map(|(label, action)| {
            let key = app.settings.shortcut(*action);
            (
                if compact {
                    if matches!(action, Action::RestoreTrash | Action::DeleteTrash) {
                        label.to_string()
                    } else {
                        key
                    }
                } else {
                    format!(" {key} {label} ")
                },
                *action,
            )
        })
        .collect::<Vec<_>>();
    let footer_height = if compact {
        1
    } else {
        toolbar_rows(area.width, &footer_labels) + 2
    };
    let zones = Layout::vertical([
        Constraint::Length(if compact { 1 } else { 2 }),
        Constraint::Length(toolbar_height),
        Constraint::Min(4),
        Constraint::Length(footer_height),
        Constraint::Length(1),
    ])
    .split(area);
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled("  BASALGRIM", palette.accent().add_modifier(Modifier::BOLD)),
            Span::styled(
                if area.width < 65 {
                    ""
                } else {
                    "  /  MOLTEN-ZHARR"
                },
                palette.muted(),
            ),
            Span::styled(
                if area.width < 65 {
                    ""
                } else {
                    "     ФАЙЛЫ ПОД КОНТРОЛЕМ"
                },
                palette.text().fg(palette.color("separator")),
            ),
        ]))
        .style(palette.text()),
        zones[0],
    );
    toolbar(app, frame, zones[1], &commands, palette);
    let file_area = if app.terminal.visible {
        let split = Layout::vertical([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(zones[2]);
        terminal::render(app, frame, split[1], palette);
        split[0]
    } else {
        zones[2]
    };
    let sidebar = match app.settings.appearance.sidebar_mode {
        crate::preferences::PanelMode::Auto => file_area.width >= 95 && !compact,
        crate::preferences::PanelMode::Always => file_area.width >= 62 && !compact,
        crate::preferences::PanelMode::Hidden => false,
    };
    app.design.sidebar_visible = sidebar;
    let body = Layout::horizontal([
        Constraint::Length(if sidebar { 24 } else { 0 }),
        Constraint::Min(30),
    ])
    .split(file_area);
    if sidebar {
        places(app, frame, body[0], palette);
    }
    let show_preview = app.settings.preview
        && match app.settings.appearance.preview_mode {
            crate::preferences::PanelMode::Auto => {
                body[1].width >= if app.settings.dual { 125 } else { 86 }
            }
            crate::preferences::PanelMode::Always => {
                body[1].width >= if app.settings.dual { 100 } else { 64 }
            }
            crate::preferences::PanelMode::Hidden => false,
        };
    app.design.preview_visible = show_preview;
    panels::buttons(
        app,
        frame,
        zones[0],
        !sidebar,
        app.settings.preview && !show_preview,
        palette,
    );
    let content = Layout::horizontal([
        Constraint::Min(28),
        Constraint::Length(if show_preview { 36 } else { 0 }),
    ])
    .split(body[1]);
    if app.settings.dual && content[0].width >= 64 {
        let panes = Layout::horizontal([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(content[0]);
        files::render(app, frame, panes[0], 0, true, palette);
        files::render(app, frame, panes[1], 1, true, palette);
    } else {
        files::render(app, frame, content[0], app.active, false, palette);
    }
    if show_preview {
        preview(app, frame, content[1], palette);
    }
    let inner = if compact {
        zones[3]
    } else {
        frame.render_widget(panel(palette, " ДЕЙСТВИЯ ", false), zones[3]);
        panel(palette, "", false).inner(zones[3])
    };
    let (mut x, mut y) = (inner.x, inner.y);
    for ((label, action), (value, _)) in shortcuts.into_iter().zip(footer_labels) {
        let key = app.settings.shortcut(action);
        let width = value.width() as u16;
        if x + width > inner.right() && x > inner.x {
            x = inner.x;
            y += 1;
        }
        if y >= inner.bottom() {
            break;
        }
        let rect = Rect::new(x, y, width.min(inner.width), 1);
        frame.render_widget(
            Paragraph::new(if compact {
                Line::from(Span::styled(value, palette.accent()))
            } else {
                Line::from(vec![
                    Span::styled(format!(" {key} "), palette.accent()),
                    Span::styled(format!("{label} "), palette.text()),
                ])
            }),
            rect,
        );
        hit(app, rect, Target::Action(action));
        x += width + 1;
    }
    let prefix = if app.busy {
        app.activity()
    } else if app.notice_error {
        " ! "
    } else {
        " · "
    };
    if let Some(feedback) = app.drag_feedback() {
        let text = if let Some(effect) = feedback.bookmark {
            effect.hint().to_owned()
        } else if feedback.count == 0 {
            format!(
                "{} файлы → {}",
                if feedback.copy {
                    "Копировать"
                } else {
                    "Переместить"
                },
                fs::clean(&feedback.destination.as_ref().unwrap().to_string_lossy())
            )
        } else if let Some(destination) = feedback.destination {
            format!(
                "{} {} → {} · Ctrl: копия · Esc: отмена",
                if feedback.copy {
                    "Копировать"
                } else {
                    "Переместить"
                },
                feedback.count,
                fs::clean(&destination.to_string_lossy())
            )
        } else {
            format!(
                "{} {} · выберите другую папку · Esc: отмена",
                if feedback.copy {
                    "Копировать"
                } else {
                    "Переместить"
                },
                feedback.count
            )
        };
        frame.render_widget(Paragraph::new(text).style(palette.accent()), zones[4]);
    } else if app.clipboard_reads_pending() || app.external_drop_reading() {
        let area = zones[4];
        let width = 8.min(area.width);
        frame.render_widget(
            Paragraph::new(if app.external_drop_reading() {
                "Чтение перетаскивания…"
            } else {
                "Чтение буфера…"
            })
            .style(palette.muted()),
            area,
        );
        let cancel = Rect::new(area.right() - width, area.y, width, area.height);
        frame.render_widget(Paragraph::new(" Стоп ").style(palette.accent()), cancel);
        hit(app, cancel, Target::Action(Action::CancelOperation));
    } else if app.busy && app.current_operation().is_some() {
        operations::status(app, frame, zones[4], palette);
    } else if let Some((id, _)) = &app.extensions.working {
        let area = zones[4];
        let width = area.width.min(8);
        let stop = Rect::new(area.right() - width, area.y, width, area.height);
        frame.render_widget(
            Paragraph::new("Расширения: выполняется…").style(palette.text()),
            Rect::new(area.x, area.y, area.width - width, area.height),
        );
        frame.render_widget(Paragraph::new(" Стоп ").style(palette.accent()), stop);
        hit(app, stop, Target::ExtensionStop(*id));
    } else if let Some(crate::app::Dialog::Edit {
        kind: crate::app::EditKind::Path(_),
        error: Some(error),
        ..
    }) = &app.dialog
    {
        frame.render_widget(
            Paragraph::new(format!(" ! {error}"))
                .style(palette.text().fg(palette.color("help_heading"))),
            zones[4],
        );
    } else {
        let mut notice_area = zones[4];
        if app.notice_error && !app.operations.is_empty() {
            let label = format!(" {} ", app.settings.shortcut(Action::Operations));
            let width = (label.width() as u16).min(notice_area.width);
            let button = Rect::new(
                notice_area.right() - width,
                notice_area.y,
                width,
                notice_area.height,
            );
            frame.render_widget(Paragraph::new(label).style(palette.accent()), button);
            hit(app, button, Target::Action(Action::Operations));
            notice_area.width = notice_area.width.saturating_sub(width);
        }
        frame.render_widget(
            Paragraph::new(format!("{prefix}{}", app.notice)).style(if app.notice_error {
                palette.text().fg(palette.color("help_heading"))
            } else {
                palette.muted()
            }),
            notice_area,
        );
    }
    dialogs::render(app, frame, palette);
}

fn toolbar_commands(app: &App, width: u16) -> Vec<(String, Action)> {
    use Action::*;
    let (field, _) = app.tab().sort.field();
    let sort = field.sort_label(app.in_trash());
    let short = field.compact_label(app.in_trash());
    let group = app.settings.grouping;
    let group = if group.enabled {
        group.field.label()
    } else {
        "нет"
    };
    let view = app.settings.view_mode().name();
    // Two cells at the end of the sort label belong to the separate direction button.
    let mut commands = vec![
        (" Действия ".into(), Commands),
        (" ← ".into(), Back),
        (" → ".into(), Forward),
        (" ↑ ".into(), Parent),
        (" ⌂ ".into(), Home),
        if app.in_trash() {
            (" Очистить корзину ".into(), EmptyTrash)
        } else {
            (" + Папка ".into(), NewFolder)
        },
        (
            format!(" {} Поиск ", app.settings.shortcut(GlobalSearch)),
            GlobalSearch,
        ),
        (format!(" Вид: {view} "), View),
        (format!(" Группировка: {group} "), Grouping),
        (format!(" Сортировка: {sort}   "), Sort),
    ];
    if toolbar_rows(width, &commands) > 1 {
        for (label, action) in &mut commands {
            *label = match action {
                GlobalSearch => "Поиск".into(),
                Grouping => format!("Группы: {group}"),
                Sort => format!("Сортировка: {sort}  "),
                _ => label.trim().to_owned(),
            }
        }
    }
    for (action, brief) in [
        (Grouping, "Группы".into()),
        (View, "Вид".into()),
        (Sort, format!("Сорт.: {sort}  ")),
        (Forward, String::new()),
        (NewFolder, String::new()),
        (EmptyTrash, String::new()),
        (Commands, "Меню".into()),
        (Sort, format!("{sort}  ")),
        (Grouping, "Гр".into()),
        (Sort, format!("{short}  ")),
    ] {
        if toolbar_rows(width, &commands) == 1 {
            break;
        }
        if brief.is_empty() {
            commands.retain(|(_, a)| *a != action);
        } else if let Some((label, _)) = commands.iter_mut().find(|(_, a)| *a == action) {
            *label = brief;
        }
    }
    commands
}

fn sort_hit(app: &mut App, rect: Rect, pane: usize, control: crate::app::SortControl) {
    hit(
        app,
        rect,
        Target::PaneSort {
            owner: crate::app::FilterOwner::current(app, pane),
            sort: app.file_tab(pane).sort,
            control,
        },
    );
}

fn sort_button(
    app: &mut App,
    frame: &mut Frame,
    rect: Rect,
    pane: usize,
    caption: &str,
    palette: Palette,
) {
    use crate::app::SortControl;
    let text = caption.trim_end();
    let arrow = if app.file_tab(pane).sort.field().1 {
        "↓"
    } else {
        "↑"
    };
    let label = Rect {
        width: (text.width() as u16).min(rect.width.saturating_sub(2)),
        ..rect
    };
    let direction = Rect::new(label.right(), rect.y, rect.right() - label.right(), 1);
    frame.render_widget(Paragraph::new(text).style(palette.accent()), label);
    frame.render_widget(
        Paragraph::new(format!(" {arrow}")).style(palette.accent().add_modifier(Modifier::BOLD)),
        direction,
    );
    sort_hit(
        app,
        label,
        pane,
        SortControl::Choose((rect.x, rect.bottom()).into()),
    );
    sort_hit(app, direction, pane, SortControl::Reverse);
}
fn toolbar_rows(width: u16, commands: &[(String, Action)]) -> u16 {
    let limit = width.saturating_sub(2);
    let mut rows = 1;
    let mut x = 0;
    for (label, _) in commands {
        let w = label.width() as u16;
        if x + w > limit && x > 0 {
            rows += 1;
            x = 0;
        }
        x += w + 1;
    }
    rows
}
fn footer_commands(app: &App, compact: bool) -> Vec<(&'static str, Action)> {
    use Action::*;
    let mut commands = if app.in_trash() {
        if compact {
            vec![
                ("Восстановить", RestoreTrash),
                ("Удалить", DeleteTrash),
                ("Операции", Operations),
            ]
        } else {
            vec![
                ("Восстановить", RestoreTrash),
                ("Удалить", DeleteTrash),
                ("Превью", Preview),
                ("Обновить", Refresh),
                ("Операции", Operations),
                ("Фильтр", Search),
                ("Сортировка", Sort),
            ]
        }
    } else {
        vec![
            ("Переименовать", Rename),
            ("Превью", Preview),
            ("Терминал", Terminal),
            ("Обновить", Refresh),
            ("Операции", Operations),
            ("Папка", NewFolder),
            ("Корзина", Trash),
            ("Сортировка", Sort),
        ]
    };
    commands.insert(0, ("Помощь", Help));
    commands.push(("Настройки", Settings));
    commands
}
fn toolbar(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    commands: &[(String, Action)],
    palette: Palette,
) {
    let block = panel(palette, "", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let (mut x, mut y) = (inner.x, inner.y);
    for (i, (label, action)) in commands.iter().enumerate() {
        let width = label.width() as u16;
        if *action == Action::View {
            let right_width = commands[i..]
                .iter()
                .map(|(s, _)| s.width() as u16)
                .sum::<u16>()
                + (commands.len() - i - 1) as u16;
            x = x.max(inner.right().saturating_sub(right_width));
        }
        if x + width > inner.right() && x > inner.x {
            x = inner.x;
            y += 1;
        }
        if y >= inner.bottom() {
            break;
        }
        let rect = Rect::new(x, y, width.min(inner.width), 1);
        if *action == Action::Sort {
            sort_button(app, frame, rect, app.active, label, palette);
        } else {
            frame.render_widget(Paragraph::new(label.clone()).style(palette.accent()), rect);
            hit(app, rect, Target::Action(*action));
        }
        x += width + 1;
    }
}
fn places(app: &mut App, frame: &mut Frame, area: Rect, palette: Palette) {
    app.bookmark_drop_area = area;
    let block = panel(palette, " МЕСТА ", false);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    if inner.is_empty() {
        return;
    }
    let path_hint = if inner.height >= 23 { 3 } else { 0 };
    let hidden = u16::from(inner.height >= 11);
    let available = inner.height.saturating_sub(path_hint + hidden);
    let clip_height = clipboard::render(
        app,
        frame,
        Rect {
            y: inner.y + hidden,
            height: available,
            ..inner
        },
        None,
        palette,
    );
    let footer = path_hint + hidden + clip_height;
    let headings = inner.height.saturating_sub(footer) >= 10;
    let end = inner.bottom().saturating_sub(footer);
    app.bookmark_drop_area.height = end.saturating_sub(area.y);
    let row = |y| Rect::new(inner.x, y, inner.width, 1);
    let images = app.icon_backend.supports_images()
        && app.settings.appearance.icon_mode == crate::preferences::IconMode::Images;
    let links = panels::links(app, images);
    // Reserve all standard links before spacing the rows out. Pinned folders
    // may scroll, but adding one must never change the established row pitch.
    let standard_rows = 3 + links.len() + app.places.len();
    let pitch = if usize::from(inner.height.saturating_sub(footer)) >= standard_rows * 2 {
        2
    } else {
        1
    };
    let section_gap = u16::from(pitch == 1 && inner.height.saturating_sub(footer) >= 13);
    let title_y = inner.y + (pitch - 1) + section_gap;
    let title = palette
        .text()
        .fg(palette.color("sidebar_title"))
        .add_modifier(Modifier::BOLD);
    frame.render_widget(Paragraph::new(" БЫСТРЫЙ ДОСТУП").style(title), row(title_y));
    let mut y = title_y + pitch;
    let reserve = links.len() + 2 * usize::from(headings) + 2 * usize::from(section_gap);
    let capacity = usize::from(end.saturating_sub(y).div_ceil(pitch)).saturating_sub(reserve);
    let items = app.quick_access_items();
    let max_offset = items.clone().count().saturating_sub(capacity);
    let offset = app.design.quick_access_offset.min(max_offset);
    let visible: Vec<_> = items
        .skip(offset)
        .take(capacity)
        .map(|i| i.into_owned())
        .collect();
    hit(
        app,
        Rect::new(inner.x, title_y, " БЫСТРЫЙ ДОСТУП".width() as u16, 1),
        Target::PlacesSection(crate::places::Section::Bookmarks),
    );
    app.design.quick_access_max = max_offset;
    app.design.quick_access_offset = offset;
    if max_offset > 0 && capacity > 0 {
        for (x, label, delta) in [
            (inner.right() - 6, " ↑ ", -1),
            (inner.right() - 3, " ↓ ", 1),
        ] {
            let rect = Rect::new(x, title_y, 3, 1);
            frame.render_widget(Paragraph::new(label).style(palette.accent()), rect);
            hit(app, rect, Target::QuickAccessScroll(delta));
        }
    }
    for item in visible {
        let rect = Rect::new(inner.x, y, inner.width, 1);
        let standard = item.source == crate::places::PlaceSource::Standard;
        let style = if !app.in_trash() && app.tab().cwd == item.path {
            if standard {
                palette
                    .text()
                    .fg(palette.color(if palette.light() {
                        "text"
                    } else {
                        "background"
                    }))
                    .bg(palette.color("selection_accent"))
            } else {
                palette.selection()
            }
        } else {
            palette.text()
        };
        let label = panels::place_label(&item);
        let target = if standard {
            Target::Place(item.path)
        } else {
            Target::SavedPlace(item.path)
        };
        panels::quick_access_row(app, frame, rect, &label, target, style, None);
        y += pitch;
    }
    for (label, target) in links {
        let heading = match target {
            Target::PlacesSection(crate::places::Section::Favorites) => Some(" БИБЛИОТЕКА"),
            Target::Action(Action::Devices) => Some(" ПОДКЛЮЧЕНИЯ"),
            _ => None,
        };
        if headings
            && let Some(text) = heading
            && y < end
        {
            y += section_gap;
            frame.render_widget(Paragraph::new(text).style(title), row(y));
            y += pitch;
        }
        if y >= end {
            break;
        }
        let trash = matches!(target, Target::Action(Action::TrashView));
        let style = if trash && app.in_trash() {
            palette.selection()
        } else {
            palette.text()
        };
        let rect = row(y);
        frame.render_widget(Paragraph::new(label).style(style), rect);
        if trash && images && rect.width >= 3 {
            let rgb = |role| match palette.color(role) {
                ratatui::style::Color::Rgb(r, g, b) => [r, g, b],
                _ => unreachable!("Palette colors are RGB"),
            };
            app.icon_slots.push(crate::icons::IconSlot {
                source: None,
                content: None,
                kind: crate::icons::IconKind::Trash,
                area: Rect::new(rect.x + 1, rect.y, 2, 1),
                foreground: rgb("text"),
                accent: rgb("selection_accent"),
                background: rgb("background"),
            });
        }
        if !trash {
            frame.render_widget(
                Paragraph::new(" ›").style(palette.accent()),
                Rect::new(rect.right() - 3, y, 3, 1),
            );
        }
        hit(app, rect, target);
        y += pitch;
    }
    for device in app.devices.snapshot.devices() {
        if y >= end {
            break;
        }
        let rect = row(y);
        frame.render_widget(
            Paragraph::new(format!(
                "    {}",
                files::shorten_name(&device.label, inner.width.saturating_sub(4).into())
            ))
            .style(palette.text()),
            rect,
        );
        hit(
            app,
            rect,
            Target::DeviceOpen {
                revision: app.devices.revision,
                key: device.key,
            },
        );
        y += pitch;
    }
    if hidden > 0 {
        let rect = row(end);
        let label = format!(
            " {}  Скрытые  {}",
            if app.settings.hidden { "●" } else { "○" },
            app.settings.shortcut(Action::Hidden)
        );
        frame.render_widget(Paragraph::new(label).style(palette.muted()), rect);
        hit(app, rect, Target::Action(Action::Hidden));
    }
    if path_hint > 0 {
        frame.render_widget(
            Paragraph::new(format!(
                " {} — перейти",
                app.settings.shortcut(Action::Path)
            ))
            .style(palette.text().fg(palette.color("separator"))),
            row(inner.bottom() - 2),
        );
    }
}
fn preview(app: &mut App, frame: &mut Frame, area: Rect, palette: Palette) {
    let block = panel(
        palette,
        format!(
            " ПРЕДПРОСМОТР · {} ",
            app.settings.shortcut(Action::Preview)
        ),
        false,
    );
    let inner = block.inner(area);
    frame.render_widget(block, area);
    app.preview_area = inner;
    if app.preview_loading && app.preview.is_none() {
        frame.render_widget(Paragraph::new(" Чтение…").style(palette.muted()), inner);
        return;
    }
    if let Some(error) = &app.preview_error {
        frame.render_widget(
            Paragraph::new(error.clone())
                .style(palette.muted())
                .wrap(ratatui::widgets::Wrap { trim: false }),
            inner,
        );
        return;
    }
    let Some(preview) = &app.preview else {
        frame.render_widget(
            Paragraph::new(" Выберите файл").style(palette.muted()),
            inner,
        );
        return;
    };
    let directory = app
        .tab()
        .entry()
        .filter(|e| e.directory && !e.symlink && !app.in_trash() && app.tab().archive.is_none());
    let compact_preview = inner.height < 14;
    let header_height = if compact_preview {
        if directory.is_some() { 3 } else { 2 }
    } else {
        preview.details.len() as u16 + 4 + if directory.is_some() { 2 } else { 0 }
    }
    .min(inner.height);
    let parts =
        Layout::vertical([Constraint::Length(header_height), Constraint::Min(0)]).split(inner);
    let mut header = vec![Line::styled(
        format!(" {}", preview.title),
        palette.accent().add_modifier(Modifier::BOLD),
    )];
    if !compact_preview {
        header.push(Line::raw(""));
        header.extend(
            preview
                .details
                .iter()
                .map(|s| Line::styled(format!(" {s}"), palette.muted())),
        );
    }
    if let Some(entry) = directory {
        let label = app
            .folder_size_label(app.active, entry)
            .map(|size| format!(" Содержимое {size}"))
            .or_else(|| {
                app.folder_sizes
                    .cached(&entry.path)
                    .map(|r| format!(" Содержимое ~{} · кэш", fs::size(r.bytes)))
            })
            .unwrap_or_else(|| " Размер не подсчитан".into());
        if !compact_preview {
            header.push(Line::styled(label, palette.muted()));
        }
        let row = Rect::new(
            parts[0].x,
            parts[0].y + header.len() as u16,
            parts[0].width,
            1,
        );
        let button = if compact_preview && let Some(size) = app.folder_size_label(app.active, entry)
        {
            format!(" Размер папки… {size}")
        } else {
            " Размер папки…".into()
        };
        header.push(Line::styled(button, palette.accent()));
        if row.bottom() <= parts[0].bottom() {
            app.hits.push((
                row,
                Target::FolderMeasure {
                    owner: crate::app::PathOwner::current(app, app.active),
                    request: app.tab().request,
                    path: entry.path.clone(),
                },
            ));
        }
    }
    header.push(Line::styled(
        " ───────────────────────────────",
        palette.text().fg(palette.color("separator")),
    ));
    frame.render_widget(Paragraph::new(header), parts[0]);
    if let Some(image) = &preview.image
        && app.icon_backend.supports_images()
        && !parts[1].is_empty()
    {
        app.preview_slot = Some(crate::preview::PreviewSlot {
            image: image.clone(),
            area: parts[1],
            background: app.settings.appearance.palette()["background"],
        });
        return;
    }
    app.preview_page = usize::from(parts[1].height).max(1);
    app.preview_offset = app
        .preview_offset
        .min(preview.lines.len().saturating_sub(app.preview_page));
    let lines = preview
        .lines
        .iter()
        .enumerate()
        .skip(app.preview_offset)
        .take(app.preview_page)
        .map(|(index, line)| {
            let Some(tokens) = preview.code.as_ref().and_then(|code| code.lines.get(index)) else {
                return Line::styled(line.as_str(), palette.text());
            };
            let mut spans = vec![Span::styled(&line[..5], palette.muted())];
            spans.extend(tokens.iter().map(|token| {
                use crate::preview::syntax::Kind;
                let style = match token.kind {
                    Kind::Plain => palette.text(),
                    Kind::Comment => palette.muted(),
                    Kind::Keyword => palette
                        .text()
                        .fg(palette.color("selection_accent"))
                        .add_modifier(Modifier::BOLD),
                    Kind::String => palette.text().fg(palette.color("help_heading")),
                    Kind::Constant => palette.text().fg(palette.color("active")),
                    Kind::Name => palette.text().fg(palette.color("folder_icon")),
                };
                Span::styled(&line[token.range.clone()], style)
            }));
            Line::from(spans)
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines), parts[1]);
}

mod search;
