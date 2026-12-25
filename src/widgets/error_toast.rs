use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Padding, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::theme;
use crate::widgets::ui;

const MAX_LINES: usize = 4;

/// A small card in the bottom-right corner, clear of the footer and the selected row's IDs.
pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let Some((message, _)) = &app.last_error else {
        return;
    };

    let max_width = area.width.saturating_sub(4).min(64);
    if max_width < 12 || area.height < 6 {
        return;
    }
    // Borders, padding and the leading glyph
    let mut chunks = ui::wrap(message, max_width as usize - 6);
    if chunks.len() > MAX_LINES {
        chunks.truncate(MAX_LINES);
        chunks[MAX_LINES - 1].push('…');
    }
    let text_width = chunks
        .iter()
        .map(|c| Span::raw(c.as_str()).width())
        .max()
        .unwrap_or(0) as u16;
    let width = (text_width + 6).min(max_width);
    let height = (chunks.len() as u16 + 2).min(area.height - 1);
    let toast = Rect {
        x: area.right() - width - 2,
        y: area.bottom() - height - 1,
        width,
        height,
    };

    let lines: Vec<Line> = chunks
        .into_iter()
        .enumerate()
        .map(|(i, chunk)| {
            let glyph = if i == 0 { "✗ " } else { "  " };
            Line::from(vec![
                Span::styled(glyph, Style::default().fg(theme::current().red)),
                ui::text(chunk),
            ])
        })
        .collect();

    frame.render_widget(Clear, toast);
    frame.render_widget(
        Paragraph::new(lines).block(
            Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .padding(Padding::horizontal(1))
                .style(Style::default().bg(theme::current().raised))
                .border_style(Style::default().fg(theme::current().edge)),
        ),
        toast,
    );
}
