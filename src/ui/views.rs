use super::*;
use crate::{
    app::{Dialog, ViewMenu},
    preferences::TilePart,
    view::ViewMode,
};
use ratatui::widgets::Wrap;

fn adjustment(
    app: &mut App,
    frame: &mut Frame,
    row: Rect,
    token: u64,
    part: Option<TilePart>,
    style: ratatui::style::Style,
    palette: Palette,
) {
    let (value, n, (min, max)) = if let Some(part) = part {
        let appearance = &app.settings.appearance;
        (
            part.display(appearance),
            part.value(appearance),
            part.bounds(),
        )
    } else {
        let n = u16::from(app.settings.view_columns);
        (n.to_string(), n, (1, 16))
    };
    frame.render_widget(
        Paragraph::new(value).centered().style(style),
        Rect::new(row.right() - 11, row.y, 8, 1),
    );
    for (x, label, delta, enabled) in [
        (row.right() - 14, " − ", -1, n > min),
        (row.right() - 3, " + ", 1, n < max),
    ] {
        let target = match (enabled, part) {
            (false, _) => Target::MenuBackground,
            (true, Some(_)) => Target::ViewTileSize { token, part, delta },
            (true, None) => Target::ViewColumns { token, delta },
        };
        let control = if enabled {
            palette.accent()
        } else {
            palette.text().fg(palette.color("separator"))
        };
        let button = Rect::new(x, row.y, 3, 1);
        frame.render_widget(
            Paragraph::new(label)
                .style(control.bg(style.bg.unwrap_or(palette.color("background")))),
            button,
        );
        hit(app, button, target);
    }
}

fn sizes(
    app: &mut App,
    frame: &mut Frame,
    area: Rect,
    palette: Palette,
    token: u64,
    selected: usize,
) {
    let row = |index: u16| Rect::new(area.x, area.y + index, area.width, 1);
    menu::heading(frame, row(0), "Размеры в сетке", palette);
    let gui = app.icon_backend == crate::icons::IconBackend::Gui;
    for (i, part) in TilePart::ALL.into_iter().enumerate() {
        let r = row(i as u16 + 1);
        let style = if selected == ViewMenu::FIRST_SIZE + i {
            palette.selection()
        } else {
            palette.text()
        };
        let label = match (part, r.width, gui) {
            (TilePart::Icon, ..=33, _) => "Значок",
            (TilePart::Details, ..=36, false) => "Данные (окно)",
            _ => part.label(gui),
        };
        frame.render_widget(Paragraph::new(format!(" {label}")).style(style), r);
        hit(
            app,
            r,
            Target::ViewTileSize {
                token,
                part: Some(part),
                delta: 0,
            },
        );
        adjustment(app, frame, r, token, Some(part), style, palette);
    }
    let reset = row(4);
    frame.render_widget(
        Paragraph::new(" Сбросить размеры").style(if selected == ViewMenu::RESET_SIZES {
            palette.selection()
        } else {
            palette.accent()
        }),
        reset,
    );
    hit(
        app,
        reset,
        Target::ViewTileSize {
            token,
            part: None,
            delta: 0,
        },
    );
}

pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let Some(Dialog::View(menu)) = &app.dialog else {
        return;
    };
    let token = menu.token;
    let selected = menu.selected;
    let screen = frame.area();
    let icons = app.settings.view_mode() == ViewMode::Icons;
    // Keep the entire grid visible whenever the preview can host the popup.
    let files_right = app.pane_areas[0].right().max(app.pane_areas[1].right());
    let width = if icons && app.design.preview_visible {
        screen.right().saturating_sub(files_right).clamp(34, 50)
    } else if icons {
        (screen.width / 2).clamp(34, 50)
    } else {
        50
    }
    .min(screen.width);
    let height = screen.height.min(if icons { 16 } else { 12 });
    // Leave the first files visible while their sizes are being adjusted.
    let area = if icons {
        Rect::new(
            screen.right() - width,
            screen.y + (screen.height - height).min(5),
            width,
            height,
        )
    } else {
        Rect::new(
            screen.x + (screen.width - width) / 2,
            screen.y + (screen.height - height) / 2,
            width,
            height,
        )
    };
    let inner = menu::popup(app, frame, area, "Вид файлов", palette);
    if inner.width < 16 || inner.height < if icons { 12 } else { 8 } {
        return;
    }
    let sections = ["Режим просмотра"; 4];
    let rows = menu::rows(frame, inner, &sections, palette);
    for (i, (mode, r)) in ViewMode::ALL.into_iter().zip(rows).enumerate() {
        frame.render_widget(
            Paragraph::new(format!(
                " {} {}",
                if mode == app.settings.view_mode() {
                    "●"
                } else {
                    "○"
                },
                mode.name()
            ))
            .style(if selected == i {
                palette.selection()
            } else {
                palette.text()
            }),
            r,
        );
        hit(app, r, Target::ViewChoose { token, mode });
    }
    let mut y = inner.y + 5;
    if icons {
        sizes(
            app,
            frame,
            Rect::new(inner.x, y, inner.width, 5),
            palette,
            token,
            selected,
        );
        y += 5;
    }
    menu::heading(
        frame,
        Rect::new(inner.x, y, inner.width, 1),
        "Столбцы",
        palette,
    );
    y += 1;
    let columns = Rect::new(inner.x, y, inner.width, 1);
    frame.render_widget(Paragraph::new(" Количество").style(palette.text()), columns);
    adjustment(app, frame, columns, token, None, palette.text(), palette);
    let description = ViewMode::ALL.get(selected).map_or_else(
        || {
            if selected == ViewMenu::RESET_SIZES {
                "Сбросит только размеры значков и подписей."
            } else {
                "← → изменить · Enter ввести число"
            }
        },
        |mode| mode.description(),
    );
    frame.render_widget(
        Paragraph::new(description)
            .wrap(Wrap { trim: false })
            .style(palette.muted()),
        Rect::new(
            inner.x,
            y + 1,
            inner.width,
            inner.bottom().saturating_sub(y + 1),
        ),
    );
}
