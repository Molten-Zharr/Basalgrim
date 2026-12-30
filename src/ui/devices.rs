use super::*;
use crate::{app::DeviceControl, devices::Kind};
use ratatui::widgets::Wrap;
pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let area = frame.area();
    let width = area.width.min(76);
    let height = area.height.min(
        (app.devices_view.rows.len() as u16)
            .saturating_add(11)
            .clamp(14, 24),
    );
    let rect = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height - height) / 2,
        width,
        height,
    );
    let inner = menu::popup(app, frame, rect, "Накопители", palette);
    if inner.width < 28 || inner.height < 9 {
        return;
    }
    let revision = app.devices_view.revision;
    if let Some(plan) = &app.devices_view.confirm {
        let label = plan
            .device
            .drive
            .as_ref()
            .map(|d| d.label.as_str())
            .unwrap_or(&plan.device.label);
        let mounted = plan.volumes.iter().filter(|v| !v.mounts.is_empty()).count();
        let label = files::shorten_name(label, inner.width.saturating_sub(11) as usize);
        frame.render_widget(
            Paragraph::new(format!("Извлечь «{label}»?\n\nОтключатся все его разделы.\nПодключено разделов: {mounted}\nЗатронуто накопителей: {}", plan.drives.len()))
                .style(palette.text()).wrap(Wrap { trim: true }),
            Rect::new(inner.x, inner.y, inner.width, inner.height - 2),
        );
        let [confirm, cancel] = cells(Rect::new(inner.x, inner.bottom() - 1, inner.width, 1));
        let enabled = !app.busy && app.devices.working.is_none() && app.devices.ready;
        button(
            app,
            frame,
            confirm,
            "Извлечь",
            Target::DeviceControl {
                revision,
                control: DeviceControl::Confirm,
            },
            if enabled {
                palette.accent()
            } else {
                palette.muted()
            },
        );
        button(
            app,
            frame,
            cancel,
            "Отмена",
            Target::DeviceControl {
                revision,
                control: DeviceControl::Back,
            },
            palette.accent(),
        );
        return;
    }
    let v = &mut app.devices_view;
    v.page = (inner.height - 8) as usize;
    if v.selected < v.offset {
        v.offset = v.selected;
    }
    if v.selected >= v.offset + v.page {
        v.offset = v.selected + 1 - v.page;
    }
    let mut hits = Vec::new();
    for (index, device) in v.rows.iter().enumerate().skip(v.offset).take(v.page) {
        let r = Rect::new(inner.x, inner.y + (index - v.offset) as u16, inner.width, 1);
        let status = device.state();
        let name_width = inner.width.saturating_sub(status.width() as u16 + 2) as usize;
        let label = files::shorten_name(&device.label, name_width);
        let padding = name_width.saturating_sub(label.width());
        frame.render_widget(
            Paragraph::new(format!(" {label}{} {status}", " ".repeat(padding))).style(
                if index == v.selected {
                    palette.selection()
                } else {
                    palette.text()
                },
            ),
            r,
        );
        hits.push((r, Target::DeviceRow { revision, index }));
    }
    let selected = v.rows.get(v.selected);
    let detail = selected
        .map(|d| {
            if let Some(v) = &d.volume {
                format!("{} · {} · {}", v.device.display(), fs::size(v.size), v.fs)
            } else {
                d.label.clone()
            }
        })
        .unwrap_or_else(|| {
            if app.devices.ready {
                "Нет доступных накопителей".into()
            } else {
                "Поиск накопителей…".into()
            }
        });
    let row = inner.bottom() - 8;
    frame.render_widget(
        Paragraph::new(files::shorten_name(
            &fs::clean(&detail),
            inner.width as usize,
        ))
        .style(palette.muted()),
        Rect::new(inner.x, row, inner.width, 1),
    );
    let mount = selected
        .and_then(|d| d.volume.as_ref())
        .and_then(|v| v.mounts.first())
        .map(|p| fs::clean(&p.to_string_lossy()))
        .unwrap_or_default();
    frame.render_widget(
        Paragraph::new(files::shorten_name(&mount, inner.width as usize)).style(palette.muted()),
        Rect::new(inner.x, row + 1, inner.width, 1),
    );
    let status = if app.devices.working.is_some() {
        "Выполняется действие…"
    } else if let Some(e) = &app.devices.error {
        e
    } else if app.notice_error {
        &app.notice
    } else {
        "Открыть — подключить и перейти"
    };
    frame.render_widget(
        Paragraph::new(status)
            .style(if app.notice_error || app.devices.error.is_some() {
                palette.text()
            } else {
                palette.muted()
            })
            .wrap(Wrap { trim: true }),
        Rect::new(inner.x, row + 2, inner.width, 2),
    );
    let free = !app.busy && app.devices.working.is_none() && app.devices.ready;
    let available =
        |kind| free && selected.is_some_and(|d| app.devices.snapshot.plan(&d.key, kind).is_ok());
    let (open, mount, unmount, eject) = (
        available(Kind::Open),
        available(Kind::Mount) && !selected.is_some_and(|d| d.mounted()),
        available(Kind::Unmount),
        available(Kind::Eject),
    );
    let count = format!(
        "Действия · {} / {}",
        if v.rows.is_empty() { 0 } else { v.selected + 1 },
        v.rows.len()
    );
    app.hits.extend(hits);
    let line = |offset| Rect::new(inner.x, row + offset, inner.width, 1);
    menu::heading(frame, line(4), &count, palette);
    let [open_area, mount_area] = cells(line(5));
    let [eject_area, unmount_area] = cells(line(6));
    let [up, refresh, down] = cells(line(7));
    for (area, label, control, enabled) in [
        (open_area, "Открыть", DeviceControl::Open, open),
        (mount_area, "Подключить", DeviceControl::Mount, mount),
        (eject_area, "Извлечь", DeviceControl::Eject, eject),
        (unmount_area, "Отключить", DeviceControl::Unmount, unmount),
        (
            up,
            "↑ Выше",
            DeviceControl::Up,
            !app.devices_view.rows.is_empty(),
        ),
        (
            refresh,
            "Обновить",
            DeviceControl::Refresh,
            app.devices.working.is_none(),
        ),
        (
            down,
            "↓ Ниже",
            DeviceControl::Down,
            !app.devices_view.rows.is_empty(),
        ),
    ] {
        button(
            app,
            frame,
            area,
            label,
            Target::DeviceControl { revision, control },
            if enabled {
                palette.accent()
            } else {
                palette.muted()
            },
        );
    }
}
