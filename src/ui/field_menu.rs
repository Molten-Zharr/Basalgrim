use super::*;
use crate::app::Dialog;
pub fn menu(app: &mut App, frame: &mut Frame, palette: Palette) {
    let Some(Dialog::FieldMenu(m)) = &app.dialog else {
        return;
    };
    let token = m.token;
    let selected = m.selected;
    let title = m.title;
    let screen = frame.area();
    let sections = m.rows.iter().map(|r| r.section).collect::<Vec<_>>();
    let w = 38.min(screen.width);
    let h = (menu::height(&sections) + 2).min(screen.height);
    let rect = Rect::new(
        m.anchor.x.min(screen.right() - w),
        m.anchor.y.min(screen.bottom() - h),
        w,
        h,
    );
    let inner = menu::popup(app, frame, rect, title, palette);
    let rows = menu::rows(frame, inner, &sections, palette);
    let Some(Dialog::FieldMenu(menu)) = &app.dialog else {
        return;
    };
    for (i, (option, row)) in menu.rows.iter().zip(rows).enumerate() {
        let enabled = option.enabled();
        let marker = match option.checked {
            Some(true) => "●",
            Some(false) => "○",
            None => "↕",
        };
        let label = &option.label;
        frame.render_widget(
            Paragraph::new(format!(
                " {marker} {}",
                files::shorten_name(label, usize::from(row.width.saturating_sub(3)))
            ))
            .style(if !enabled {
                palette.muted()
            } else if i == selected {
                palette.selection()
            } else {
                palette.text()
            }),
            row,
        );
        app.hits.push((row, Target::FieldMenuRow { token, row: i }));
    }
}
