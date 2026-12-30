//! Section labels are decoration. Indices, keyboard movement and hit regions
//! always address real options, including disabled ones.
use super::*;
use ratatui::widgets::Clear;

pub fn popup(app: &mut App, frame: &mut Frame, rect: Rect, title: &str, palette: Palette) -> Rect {
    app.icon_slots
        .retain(|s| s.area.intersection(rect).is_empty());
    if app
        .preview_slot
        .as_ref()
        .is_some_and(|s| !s.area.intersection(rect).is_empty())
    {
        app.preview_slot = None;
    }
    app.hits.clear();
    hit(app, frame.area(), Target::DismissMenu);
    hit(app, rect, Target::MenuBackground);
    frame.render_widget(Clear, rect);
    let block = panel(palette, format!(" {title} "), true);
    let inner = block.inner(rect);
    frame.render_widget(block, rect);
    if rect.width >= 4 {
        let close = Rect::new(rect.right() - 4, rect.y, 3, 1);
        button(app, frame, close, "×", Target::Cancel, palette.accent());
    }
    inner
}

pub fn heading(frame: &mut Frame, area: Rect, label: &str, palette: Palette) {
    let label = format!(
        " {} ",
        files::shorten_name(label, area.width.saturating_sub(2).into())
    );
    let line = Line::from(vec![
        Span::styled(label.clone(), palette.accent().add_modifier(Modifier::BOLD)),
        Span::styled(
            "─".repeat(usize::from(area.width).saturating_sub(label.width() + 1)),
            palette.text().fg(palette.color("separator")),
        ),
    ]);
    frame.render_widget(Paragraph::new(line), area);
}

pub fn height(sections: &[&str]) -> u16 {
    (sections.len() + sections.chunk_by(|a, b| a == b).count()) as u16
}

/// When the screen has room only for options, place section labels beside
/// their first item. This keeps all choices clickable even at 34 × 14.
pub fn rows(frame: &mut Frame, area: Rect, sections: &[&str], palette: Palette) -> Vec<Rect> {
    let inline = height(sections) > area.height;
    let rail = if inline {
        (sections.iter().map(|s| s.width()).max().unwrap_or(0) as u16 + 2).min(area.width / 3)
    } else {
        0
    };
    let mut y = area.y;
    let mut rows = Vec::with_capacity(sections.len());
    for (index, &section) in sections.iter().enumerate() {
        let first = index == 0 || sections[index - 1] != section;
        if y >= area.bottom() {
            break;
        }
        if inline {
            if first {
                frame.render_widget(
                    Paragraph::new(files::shorten_name(section, rail.saturating_sub(1).into()))
                        .style(palette.accent().add_modifier(Modifier::BOLD)),
                    Rect::new(area.x, y, rail, 1),
                );
            }
            if rail > 0 {
                frame.render_widget(
                    Paragraph::new("│").style(palette.text().fg(palette.color("separator"))),
                    Rect::new(area.x + rail - 1, y, 1, 1),
                );
            }
        } else if first {
            heading(frame, Rect::new(area.x, y, area.width, 1), section, palette);
            y += 1;
        }
        rows.push(Rect::new(area.x + rail, y, area.width - rail, 1));
        y += 1;
    }
    rows
}
