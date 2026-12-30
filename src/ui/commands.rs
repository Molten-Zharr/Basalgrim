use super::*;
use crate::app::Dialog;
use crate::preferences::BorderWeight;
pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let items = app.command_items();
    let area = frame.area();
    let Some(Dialog::Commands(menu)) = &app.dialog else {
        return;
    };
    let sections = items
        .iter()
        .map(|item| item.section(menu.context))
        .collect::<Vec<_>>();
    let chrome = if palette.borders == BorderWeight::None {
        1
    } else {
        2
    };
    let wanted = menu::height(&sections) + chrome;
    let scrolling = wanted > area.height;
    let title = app.command_title();
    let wanted_width = items
        .iter()
        .map(|item| item.action.name().width() + app.settings.shortcut(item.action).width() + 5)
        .max()
        .unwrap_or(0)
        .max(title.width() + 8)
        .max(34);
    let width = area.width.min(wanted_width.min(u16::MAX as usize) as u16);
    let height = area.height.min(wanted);
    let rect = Rect::new(
        menu.anchor
            .x
            .min(area.right().saturating_sub(width))
            .max(area.x),
        menu.anchor
            .y
            .min(area.bottom().saturating_sub(height))
            .max(area.y),
        width,
        height,
    );
    let inner = menu::popup(app, frame, rect, &title, palette);
    let inset = u16::from(scrolling);
    let body = Rect::new(
        inner.x,
        inner.y + inset,
        inner.width,
        inner.height.saturating_sub(2 * inset),
    );
    if body.height < 2 {
        return;
    }
    if items.is_empty() {
        frame.render_widget(
            Paragraph::new(" Нет доступных действий").style(palette.muted()),
            body,
        );
        return;
    }
    let Some(Dialog::Commands(menu)) = &mut app.dialog else {
        return;
    };
    menu.selected = menu.selected.min(items.len() - 1);
    let selected = menu.selected;
    let mut offset = menu.offset.min(selected);
    let mut end = selected + 1;
    // Keep a heading with its first visible command, also midway through a long section.
    while menu::height(&sections[offset..end]) > body.height {
        offset += 1;
    }
    while end < items.len() && menu::height(&sections[offset..=end]) <= body.height {
        end += 1;
    }
    if end == items.len() {
        while offset > 0 && menu::height(&sections[offset - 1..end]) <= body.height {
            offset -= 1;
        }
    }
    let capacity = end - offset;
    menu.offset = offset;
    menu.capacity = capacity;
    if scrolling {
        let top = Rect::new(inner.x, inner.y, inner.width, 1);
        if offset > 0 {
            button(
                app,
                frame,
                top,
                "↑ Выше",
                Target::CommandScroll(-(capacity as isize)),
                palette.accent(),
            );
        } else {
            frame.render_widget(
                Paragraph::new("Esc закрывает меню")
                    .centered()
                    .style(palette.muted()),
                top,
            );
        }
    }
    let rows = menu::rows(frame, body, &sections[offset..end], palette);
    for (index, row) in (offset..end).zip(rows) {
        let item = &items[index];
        let style = if !item.enabled {
            palette.muted()
        } else if index == selected {
            palette.selection()
        } else {
            palette.text()
        };
        let shortcut = app.settings.shortcut(item.action);
        let label = if item.action == Action::Sort {
            "Сортировка ›"
        } else if item.action == Action::Grouping {
            "Группировка ›"
        } else if item.action == Action::SelectAll && app.tab().filter_run.is_some() {
            "Выбрать страницу"
        } else {
            item.action.name()
        };
        let available = usize::from(row.width).saturating_sub(3);
        let shortcut = files::shorten_name(&shortcut, available.saturating_sub(10));
        let label = files::shorten_name(label, available.saturating_sub(shortcut.width()));
        let gap = usize::from(row.width).saturating_sub(label.width() + shortcut.width() + 2);
        let key = if item.enabled && index != selected {
            palette.muted()
        } else {
            style
        };
        let text = Line::from(vec![
            Span::styled(format!(" {label}{}", " ".repeat(gap)), style),
            Span::styled(format!("{shortcut} "), key),
        ]);
        frame.render_widget(Paragraph::new(text).style(style), row);
        // Disabled commands consume clicks and own the same one-row hover area.
        // Activation still checks availability in App::choose_command.
        hit(app, row, Target::Command(index));
    }
    if !scrolling {
        return;
    }
    let bottom = Rect::new(inner.x, inner.bottom().saturating_sub(1), inner.width, 1);
    if offset + capacity < items.len() {
        button(
            app,
            frame,
            bottom,
            "↓ Ниже",
            Target::CommandScroll(capacity as isize),
            palette.accent(),
        );
    } else {
        button(
            app,
            frame,
            bottom,
            "Закрыть",
            Target::Cancel,
            palette.accent(),
        );
    }
}
