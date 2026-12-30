use super::*;
use crate::{app::Dialog, view::ViewMode};
use ratatui::widgets::Wrap;
pub fn render(app: &mut App, frame: &mut Frame, palette: Palette) {
    let Some(Dialog::View(menu)) = &app.dialog else {
        return;
    };
    let token = menu.token;
    let selected = menu.selected;
    let screen = frame.area();
    let area = Rect::new(
        screen.x + screen.width.saturating_sub(50) / 2,
        screen.y + screen.height.saturating_sub(12) / 2,
        screen.width.min(50),
        screen.height.min(12),
    );
    let inner = menu::popup(app, frame, area, "Вид файлов", palette);
    if inner.width < 12 || inner.height < 8 {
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
    menu::heading(
        frame,
        Rect::new(inner.x, inner.y + 5, inner.width, 1),
        "Столбцы",
        palette,
    );
    let y = inner.y + 6;
    let label = format!(" Количество: {}", app.settings.view_columns);
    frame.render_widget(
        Paragraph::new(label).style(palette.muted()),
        Rect::new(inner.x, y, inner.width.saturating_sub(10), 1),
    );
    for (x, label, delta) in [
        (inner.right() - 9, " − ", -1),
        (inner.right() - 4, " + ", 1),
    ] {
        let r = Rect::new(x, y, 3, 1);
        frame.render_widget(Paragraph::new(label).style(palette.accent()), r);
        hit(app, r, Target::ViewColumns { token, delta });
    }
    frame.render_widget(
        Paragraph::new(ViewMode::ALL[selected].description())
            .wrap(Wrap { trim: false })
            .style(palette.muted()),
        Rect::new(
            inner.x,
            inner.y + 7,
            inner.width,
            inner.height.saturating_sub(7),
        ),
    );
}
