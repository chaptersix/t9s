use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Block;
use ratatui::Frame;

use crate::app::App;
use crate::theme::{self, Theme};
use crate::widgets::ui;

const WIDTH: u16 = 46;
const MAX_ROWS: u16 = 16;

/// Unlike other modals this leaves the app undimmed and mostly uncovered,
/// because the app is the preview.
pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let Some(picker) = &app.theme_picker else {
        return;
    };
    let height = (picker.total() as u16).min(MAX_ROWS) + 6;
    let inner = ui::surface(frame, placement(area, height));
    let [input, top_rule, list, bottom_rule, footer] = ui::palette_rows(inner);

    frame.render_widget(
        ui::input_line("›", &app.input_buffer, "Find a theme…", input.width),
        input,
    );
    ui::rule(frame, top_rule);

    let count = picker.matches().len();
    if count == 0 {
        frame.render_widget(Line::from(ui::muted("No matching themes")), ui::inset(list));
    }
    // Keep the selection centred, so there's context on both sides
    let rows = list.height as usize;
    let selected = picker.selected_index();
    let skip = selected
        .saturating_sub(rows / 2)
        .min(count.saturating_sub(rows));
    for (y, (i, entry)) in picker
        .matches()
        .enumerate()
        .skip(skip)
        .take(rows)
        .enumerate()
    {
        let row = Rect {
            y: list.y + y as u16,
            height: 1,
            ..list
        };
        let mut label = ui::text(entry.label());
        let current = entry.setting == picker.current;
        let mut marker = ui::muted(if current { "current  " } else { "" });
        if i == selected {
            let accent = theme::current().accent;
            let on_accent = Style::default().fg(theme::current().on(accent));
            frame.render_widget(Block::default().style(Style::default().bg(accent)), row);
            label = ui::strong(entry.label()).patch_style(on_accent);
            marker = marker.patch_style(on_accent);
        }
        let mut right = vec![marker];
        right.extend(swatch(&entry.theme));
        ui::split_line(frame, ui::inset(row), Line::from(label), Line::from(right));
    }

    ui::rule(frame, bottom_rule);
    frame.render_widget(
        ui::footer_hints(
            &[("Preview", "↑↓"), ("Cancel", "Esc"), ("Use", "↵")],
            footer.width,
        ),
        footer,
    );
}

/// Beside the content when there's room, otherwise over the bottom half.
fn placement(area: Rect, height: u16) -> Rect {
    if area.width >= WIDTH * 2 {
        // Short panes need every row for the list
        let margin = if area.height >= 20 { 2 } else { 0 };
        let height = height.min(area.height - 2 * margin);
        Rect {
            x: area.right() - WIDTH - 2,
            y: area.y + margin,
            width: WIDTH,
            height,
        }
    } else {
        let height = height.min((area.height / 2).max(10)).min(area.height);
        Rect {
            y: area.bottom() - height,
            height,
            ..area
        }
    }
}

/// A sample of the theme's status colours on its own background.
fn swatch(theme: &Theme) -> Vec<Span<'static>> {
    let on_surface = Style::default().bg(theme.surface);
    let mut spans = vec![Span::styled(" ", on_surface)];
    for color in [theme.blue, theme.green, theme.yellow, theme.red] {
        spans.push(Span::styled("●", on_surface.fg(color)));
        spans.push(Span::styled(" ", on_surface));
    }
    spans
}
