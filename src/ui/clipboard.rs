//! File clipboard disclosure shared by the sidebar and the compact Places panel.
use super::*;
use crate::app::{ClipboardContents, ClipboardControl};
use ratatui::widgets::Wrap;

/// Grow upward so another click at the same position closes the box.
/// The returned height is reserved before laying out any place links.
pub(super) fn render(
    app: &mut App,
    frame: &mut Frame,
    space: Rect,
    overlay: Option<u64>,
    palette: Palette,
) -> u16 {
    if space.height == 0 || space.width < 18 {
        return 0;
    }
    let reserve = if overlay.is_some() { 3 } else { 7 };
    let limit = space.height.saturating_sub(reserve).clamp(1, 7);
    let view = &app.clipboard_view;
    let revision = view.revision;
    let target = |control| Target::Clipboard {
        panel: overlay,
        revision,
        control,
    };
    let width = usize::from(space.width - 2);
    let row = |y| Rect::new(space.x + 1, y, space.width - 2, 1);
    let toggle = row(space.bottom() - 1);
    let (label, paths, note) = match app.clipboard_contents() {
        ClipboardContents::Empty => {
            frame.render_widget(Paragraph::new("Буфер пуст").style(palette.muted()), toggle);
            return 1;
        }
        ClipboardContents::Files(clip) => {
            let mode = if clip.cut {
                "перенос"
            } else {
                "копия"
            };
            let count = clip.paths.len();
            let mut label = format!("{mode} · {count}");
            if label.width() + 8 > width {
                label = format!("{mode} {count}");
            }
            (label, clip.paths.as_slice(), None)
        }
        ClipboardContents::External(_) => ("из системы".into(), &[][..], None),
        ClipboardContents::Reading => ("из системы".into(), &[][..], Some("Чтение…")),
        ClipboardContents::Unavailable => ("из системы".into(), &[][..], Some("Ошибка чтения")),
    };
    let page = usize::from(limit.saturating_sub(2));
    let expanded = view.expanded && page > 0;
    let offset = view.offset.min(paths.len().saturating_sub(page));
    let count = if expanded { page.min(paths.len()) } else { 0 };
    let names = paths[offset..offset + count]
        .iter()
        .map(|path| {
            let name = fs::clean(
                &path
                    .file_name()
                    .unwrap_or(path.as_os_str())
                    .to_string_lossy(),
            );
            // A single item can use the space otherwise occupied by its neighbours.
            let budget = if paths.len() == 1 {
                page * (width - 2)
            } else {
                width - 2
            };
            Paragraph::new(files::shorten_name(&name, budget))
                .wrap(Wrap { trim: false })
                .style(palette.text())
        })
        .collect::<Vec<_>>();
    let height = if !expanded {
        1
    } else if let [name] = &names[..] {
        name.line_count(space.width - 4).clamp(1, page) as u16 + 2
    } else {
        count.max(1) as u16 + 2
    };
    let area = Rect::new(space.x, space.bottom() - height, space.width, height);
    let mut hits = Vec::new();
    if expanded {
        frame.render_widget(panel(palette, "", false), area);
        if paths.len() > page {
            let mut range = format!(" {}–{} / {} ", offset + 1, offset + count, paths.len());
            if range.width() > width - 6 {
                range = format!(" {}–{} ", offset + 1, offset + count);
            }
            let top = row(area.y);
            frame.render_widget(
                Paragraph::new(files::shorten_name(&range, width - 6))
                    .centered()
                    .style(palette.muted()),
                top,
            );
            for (x, arrow, direction, enabled) in [
                (top.x, " ↑ ", -1, offset > 0),
                (top.right() - 3, " ↓ ", 1, offset + count < paths.len()),
            ] {
                let area = Rect::new(x, top.y, 3, 1);
                let style = if enabled {
                    palette.accent()
                } else {
                    palette.text().fg(palette.color("separator"))
                };
                frame.render_widget(Paragraph::new(arrow).style(style), area);
                if enabled {
                    hits.push((
                        area,
                        target(ClipboardControl::Scroll(direction * page as isize)),
                    ));
                }
            }
        }
        if let Some(text) = note {
            frame.render_widget(Paragraph::new(text).style(palette.muted()), row(area.y + 1));
        }
        for (i, name) in names.into_iter().enumerate() {
            let mut r = row(area.y + 1 + i as u16);
            r.height = if count == 1 { height - 2 } else { 1 };
            frame.render_widget(
                name,
                Rect {
                    x: r.x + 1,
                    width: r.width - 2,
                    ..r
                },
            );
            hits.push((r, target(ClipboardControl::Item(offset + i))));
        }
    }
    let title = if expanded {
        "▼ Буфер"
    } else {
        "▶ Буфер"
    };
    let label = files::shorten_name(&label, width.saturating_sub(title.width() + 1));
    let gap = width.saturating_sub(title.width() + label.width());
    frame.render_widget(
        Paragraph::new(Line::from(vec![
            Span::styled(title, palette.accent()),
            Span::styled(" ".repeat(gap), palette.text()),
            Span::styled(label, palette.muted()),
        ])),
        toggle,
    );
    hits.push((toggle, target(ClipboardControl::Toggle)));
    app.hits.extend(hits);
    app.clipboard_view.area = area;
    app.clipboard_view.offset = offset;
    app.clipboard_view.page = page;
    height
}

/// Resolve the topmost hit after any modal has replaced the underlying regions.
pub(super) fn path_hint(app: &App, frame: &mut Frame, palette: Palette) {
    if !app.clipboard_view.expanded
        || app.busy
        || app.clipboard_reads_pending()
        || app.external_drop_reading()
        || app.extensions.working.is_some()
        || app.notice_error
        || app.dragging_files()
        || app.external_drag_active()
        || app.selection_area().is_some()
    {
        return;
    }
    let Some(point) = app.pointer else { return };
    let Some((
        _,
        Target::Clipboard {
            control: ClipboardControl::Item(index),
            ..
        },
    )) = app.hits.iter().rev().find(|(area, _)| area.contains(point))
    else {
        return;
    };
    let ClipboardContents::Files(files) = app.clipboard_contents() else {
        return;
    };
    let Some(path) = files.paths.get(*index) else {
        return;
    };
    let area = frame.area();
    let label = fs::clean(&path.to_string_lossy());
    let status = Rect::new(area.x, area.bottom() - 1, area.width, 1);
    frame.render_widget(ratatui::widgets::Clear, status);
    frame.render_widget(
        Paragraph::new(format!(
            " {}",
            files::shorten_name(&label, usize::from(area.width - 1))
        ))
        .style(palette.text()),
        status,
    );
}
