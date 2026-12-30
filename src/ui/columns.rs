use super::*;
use crate::{app::Dialog, columns::Column};
pub fn menu(app: &mut App, frame: &mut Frame, palette: Palette) {
    let Some(Dialog::Columns(menu)) = &app.dialog else {
        return;
    };
    let token = menu.token;
    let selected = menu.selected;
    let revision = menu.context.revision;
    let screen = frame.area();
    let w = 32.min(screen.width);
    let sections = Column::ALL.map(|c| c.section());
    let h = (menu::height(&sections) + 3).min(screen.height);
    let area = Rect::new(
        menu.anchor.x.min(screen.right() - w),
        menu.anchor.y.min(screen.bottom() - h),
        w,
        h,
    );
    let inner = menu::popup(app, frame, area, "Колонки", palette);
    let body = Rect {
        height: inner.height.saturating_sub(1),
        ..inner
    };
    let rows = menu::rows(frame, body, &sections, palette);
    for (i, (column, r)) in Column::ALL.into_iter().zip(rows).enumerate() {
        let enabled = app
            .settings
            .list_columns
            .columns
            .iter()
            .any(|s| s.column == column);
        frame.render_widget(
            Paragraph::new(format!(
                " {} {}",
                if enabled { "√" } else { "□" },
                column.label()
            ))
            .style(if selected == i {
                palette.selection()
            } else {
                palette.text()
            }),
            r,
        );
        hit(
            app,
            r,
            Target::ColumnToggle {
                token,
                revision,
                column,
            },
        );
    }
    if inner.height > 10 {
        frame.render_widget(
            Paragraph::new("Имя всегда включено").style(palette.muted()),
            Rect::new(inner.x, inner.bottom() - 1, inner.width, 1),
        );
    }
}
