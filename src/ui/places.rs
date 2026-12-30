use super::*;
use crate::{
    app::PlaceControl,
    places::{PlaceSource, Section},
};
pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let area = frame.area();
    let rect = Rect::new(
        area.x + area.width.saturating_sub(84) / 2,
        area.y + area.height.saturating_sub(24) / 2,
        area.width.min(84),
        area.height.min(24),
    );
    let inner = menu::popup(app, frame, rect, "Места", palette);
    if inner.width < 28 || inner.height < 9 {
        return;
    }
    let row = |y| Rect::new(inner.x, y, inner.width, 1);
    for (r, section) in cells::<3>(row(inner.y)).into_iter().zip(Section::ALL) {
        let label = if section == Section::Bookmarks && r.width < 14 {
            "Папки"
        } else {
            section.label()
        };
        let style = if section == app.places_view.section {
            palette.selection()
        } else {
            palette.accent()
        };
        button(app, frame, r, label, Target::PlacesSection(section), style);
    }
    let view = &mut app.places_view;
    let first_row = inner.y + if inner.height >= 15 { 2 } else { 1 };
    let pitch = if inner.height >= 18 { 2 } else { 1 };
    let detail_row = inner.bottom() - (4 + 2 * pitch);
    view.page = usize::from(detail_row - first_row);
    if view.selected < view.offset {
        view.offset = view.selected;
    }
    if view.selected >= view.offset + view.page {
        view.offset = view.selected + 1 - view.page;
    }
    let revision = view.revision;
    let mut hits = Vec::new();
    for (index, item) in view
        .rows
        .iter()
        .enumerate()
        .skip(view.offset)
        .take(view.page)
    {
        let r = Rect::new(
            inner.x,
            first_row + (index - view.offset) as u16,
            inner.width,
            1,
        );
        let label = panels::place_label(item);
        frame.render_widget(
            Paragraph::new(super::files::shorten_name(&label, usize::from(r.width))).style(
                if index == view.selected {
                    palette.selection()
                } else {
                    palette.text()
                },
            ),
            r,
        );
        hits.push((r, Target::PlacesRow { revision, index }));
    }
    let selected = view.rows.get(view.selected);
    let detail = selected
        .map(|i| fs::clean(&i.path.to_string_lossy()))
        .unwrap_or_else(|| {
            if view.filter.is_empty() {
                if view.section == Section::Bookmarks {
                    "В быстром доступе пока пусто".into()
                } else {
                    "Здесь пока пусто".into()
                }
            } else {
                "Нет совпадений".into()
            }
        });
    frame.render_widget(
        Paragraph::new(super::files::shorten_name(&detail, inner.width as usize))
            .style(palette.muted()),
        row(if selected.is_some() {
            detail_row
        } else {
            first_row
        }),
    );
    let status = app
        .library
        .error
        .as_deref()
        .or_else(|| app.library.snapshot.warnings.first().map(String::as_str))
        .unwrap_or(if app.library.pending > 0 {
            "Чтение / сохранение…"
        } else if view.section == Section::Bookmarks {
            if selected.is_some() {
                "Delete — убрать из списка"
            } else {
                "Закрепите нужную папку"
            }
        } else {
            "Файл останется на диске"
        });
    frame.render_widget(
        Paragraph::new(status).style(palette.muted()),
        Rect::new(inner.x, detail_row + 1, inner.width, 1),
    );
    let page = format!(
        "Действия · {} / {}",
        if view.rows.is_empty() {
            0
        } else {
            view.selected + 1
        },
        view.rows.len()
    );
    menu::heading(frame, row(detail_row + 2), &page, palette);
    let has_item = selected.is_some();
    let remove = has_item && app.library.writable();
    let rename = has_item
        && app.library.writable()
        && view.section != Section::Recent
        && selected.is_some_and(|i| i.source == PlaceSource::Personal);
    for (r, target) in hits {
        hit(app, r, target);
    }
    let [open, reveal, remove_area] = cells(row(detail_row + 3));
    let [add, name, filter] = cells(row(detail_row + 3 + pitch));
    let [up, refresh, down] = cells(row(detail_row + 3 + 2 * pitch));
    for (area, label, control, enabled) in [
        (open, "Открыть", PlaceControl::Open, has_item),
        (reveal, "В папку", PlaceControl::Reveal, has_item),
        (remove_area, "Убрать", PlaceControl::Remove, remove),
        (
            add,
            if add.width >= 16 {
                "Закрепить папку"
            } else {
                "Закрепить"
            },
            PlaceControl::Add,
            app.places_view.section == Section::Bookmarks && app.can_bookmark(),
        ),
        (name, "Название", PlaceControl::Rename, rename),
        (filter, "Фильтр /", PlaceControl::Filter, true),
        (up, "↑ Выше", PlaceControl::Up, has_item),
        (
            refresh,
            "Обновить",
            PlaceControl::Refresh,
            app.library.pending == 0,
        ),
        (down, "↓ Ниже", PlaceControl::Down, has_item),
    ] {
        button(
            app,
            frame,
            area,
            label,
            Target::PlacesControl { revision, control },
            if enabled {
                palette.accent()
            } else {
                palette.muted()
            },
        );
    }
}
