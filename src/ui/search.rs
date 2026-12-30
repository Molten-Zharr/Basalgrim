use super::*;
use crate::app::SearchScope;
pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let area = frame.area();
    let rect = Rect::new(
        area.x + (area.width.saturating_sub(96)) / 2,
        area.y + (area.height.saturating_sub(28)) / 2,
        area.width.min(96),
        area.height.min(28),
    );
    let inner = menu::popup(app, frame, rect, "Поиск по имени", palette);
    if inner.height < 9 || inner.width < 28 {
        return;
    }
    let Some(view) = &app.search else { return };
    let scope = view.scope;
    let generation = view.generation;
    let root = fs::clean(&view.root.to_string_lossy());
    let row = |y| Rect::new(inner.x, y, inner.width, 1);
    let compact = inner.width < 55;
    let labels = if compact {
        ["Везде", "Домашняя", "Текущая"]
    } else {
        ["Весь компьютер", "Домашняя папка", "Текущая папка"]
    };
    for ((area, item), label) in cells::<3>(row(inner.y))
        .into_iter()
        .zip(SearchScope::ALL)
        .zip(labels)
    {
        let available = item != SearchScope::Current || app.filter_deep_allowed(app.active);
        let style = if item == scope {
            palette.selection()
        } else if available {
            palette.accent()
        } else {
            palette.muted()
        };
        button(
            app,
            frame,
            area,
            label,
            Target::SearchScope(generation, item),
            style,
        );
    }
    let hint = if compact {
        ""
    } else {
        "  ·  Tab меняет область"
    };
    let root = files::shorten_name(
        &root,
        usize::from(inner.width).saturating_sub(hint.width() + 1),
    );
    frame.render_widget(
        Paragraph::new(format!(" {root}{hint}")).style(palette.muted()),
        row(inner.y + 1),
    );
    frame.render_widget(
        Paragraph::new(" Имя: ").style(palette.text()),
        row(inner.y + 2),
    );
    super::text_edit::field(
        app,
        frame,
        Rect::new(inner.x + 6, inner.y + 2, inner.width - 7, 1),
        palette,
    );
    let Some(view) = &mut app.search else {
        return;
    };
    view.page = usize::from(inner.height - 8);
    view.selected = view
        .selected
        .min(view.worker.results.total.saturating_sub(1));
    if view.selected < view.offset {
        view.offset = view.selected;
    }
    if view.selected >= view.offset + view.page {
        view.offset = view.selected + 1 - view.page;
    }
    view.worker.request_page(view.offset);
    let result = &view.worker.results;
    let query = !view.query.trim().is_empty();
    let status = if !query {
        "Введите часть имени".into()
    } else if result.done
        && result.total == 0
        && result.failure.is_none()
        && !result.stopped
        && result.errors == 0
    {
        "Совпадений нет".into()
    } else if inner.width < 60 {
        format!("{} · найдено {}", result.status(), result.total)
    } else {
        format!(
            "{} · {} найдено · {} проверено",
            result.status(),
            result.total,
            result.scanned
        )
    };
    frame.render_widget(
        Paragraph::new(status).style(palette.text()),
        row(inner.y + 3),
    );
    let details = result.failure.clone().unwrap_or_else(|| {
        let hidden = if app.settings.hidden {
            "Со скрытыми"
        } else {
            "Без скрытых"
        };
        if result.errors == 0 {
            hidden.to_owned()
        } else {
            format!("Пропущено {} · {hidden}", result.errors)
        }
    });
    frame.render_widget(
        Paragraph::new(details).style(palette.muted()),
        row(inner.y + 4),
    );
    let mut hits = Vec::new();
    for (index, path) in result
        .paths
        .iter()
        .enumerate()
        .map(|(index, path)| (result.offset + index, path))
        .filter(|(index, _)| *index >= view.offset && *index < view.offset + view.page)
    {
        let line = row(inner.y + 5 + (index - view.offset) as u16);
        let visible = if scope == SearchScope::Computer {
            path
        } else {
            path.strip_prefix(&view.root).unwrap_or(path)
        };
        let text = fs::clean(&visible.to_string_lossy());
        frame.render_widget(
            Paragraph::new(format!(
                "{} {}",
                if index == view.selected { ">" } else { " " },
                super::files::shorten_name(&text, usize::from(inner.width.saturating_sub(2)))
            ))
            .style(if index == view.selected {
                palette.selection()
            } else {
                palette.text()
            }),
            line,
        );
        hits.push((line, Target::SearchOpen(generation, index)));
    }
    let index = view.selected;
    let page = view.page as isize;
    let available = result.path(index).is_some();
    let running = !result.done;
    app.hits.extend(hits);
    for (area, (text, target)) in cells::<3>(row(inner.bottom() - 3)).into_iter().zip([
        ("↑ Выше", Target::SearchMove(-page)),
        ("↓ Ниже", Target::SearchMove(page)),
        ("В конец", Target::SearchMove(isize::MAX)),
    ]) {
        button(
            app,
            frame,
            area,
            text,
            target,
            if available {
                palette.accent()
            } else {
                palette.muted()
            },
        );
    }
    let [retry, stop] = cells(row(inner.bottom() - 2));
    let [open, close] = cells(row(inner.bottom() - 1));
    for (area, text, target, enabled) in [
        (retry, "Повторить F5", Target::SearchRetry, query),
        (stop, "Стоп", Target::SearchStop, running),
        (
            open,
            "Перейти · Enter",
            Target::SearchOpen(generation, index),
            available,
        ),
        (close, "Закрыть · Esc", Target::Cancel, true),
    ] {
        button(
            app,
            frame,
            area,
            text,
            target,
            if enabled {
                palette.accent()
            } else {
                palette.muted()
            },
        );
    }
    super::text_edit::menu(app, frame, palette);
}
