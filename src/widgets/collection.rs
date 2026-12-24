use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, HighlightSpacing, Row, Table};
use ratatui::Frame;

use crate::app::App;
use crate::kinds::{collection_spec, Column, KindId};
use crate::theme;
use crate::widgets::ui;

const COLUMN_SPACING: u16 = 2;
const MARKER: &str = "▌ ";

pub fn render(app: &mut App, frame: &mut Frame, area: Rect, kind: KindId) {
    let spec = collection_spec(kind);
    let rows = (spec.rows)(app);
    let loaded = rows.as_ref().map(Vec::len).unwrap_or(0);
    let query = app.search_query_for_kind(kind);
    let total = match kind {
        KindId::WorkflowExecution => app.workflow_count,
        KindId::ActivityExecution => app.activity_count,
        KindId::Schedule => None,
    }
    .map(|count| count.max(loaded as u64))
    .unwrap_or(loaded as u64);

    let mut title = vec![ui::strong(kind.label())];
    if let Some(query) = &query {
        title.push(ui::muted("   filter "));
        title.push(Span::styled(
            query.clone(),
            Style::default().fg(theme::UV_TEXT),
        ));
    }
    let position = match (spec.table_state)(app).selected() {
        Some(selected) if loaded > 0 => {
            format!("{} of {}", selected.min(loaded - 1) + 1, total)
        }
        _ => String::new(),
    };
    let body = ui::titled_panel(
        frame,
        area,
        Line::from(title),
        Line::from(ui::muted(position)),
    );

    let noun = kind.label().to_lowercase();
    let rows = match rows {
        None => {
            ui::placeholder(frame, body, &format!("Loading {noun}…"), "");
            return;
        }
        Some(rows) if rows.is_empty() => {
            if query.is_some() {
                ui::placeholder(
                    frame,
                    body,
                    &format!("No {noun} match this filter"),
                    "Press / to change it, or submit an empty filter to clear it",
                );
            } else {
                ui::placeholder(
                    frame,
                    body,
                    &format!("No {noun} in {}", app.namespace),
                    "Press : and choose Namespace to look elsewhere",
                );
            }
            return;
        }
        Some(rows) => rows,
    };

    // Resolve column widths here rather than in Table, so cells can be cut with an ellipsis
    let visible: Vec<(usize, &Column)> = spec
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| body.width >= column.min_width)
        .collect();
    let columns_area = Rect {
        width: body.width.saturating_sub(MARKER.chars().count() as u16),
        ..body
    };
    let widths: Vec<u16> = Layout::horizontal(visible.iter().map(|(_, c)| c.width))
        .flex(Flex::Start)
        .spacing(COLUMN_SPACING)
        .split(columns_area)
        .iter()
        .map(|r| r.width)
        .collect();

    let header = Row::new(visible.iter().map(|(_, c)| Cell::from(ui::muted(c.label))));
    let rows = rows.into_iter().map(|mut cells| {
        Row::new(
            visible
                .iter()
                .zip(&widths)
                .map(|((i, _), width)| {
                    Cell::from(ui::truncate(
                        std::mem::take(&mut cells[*i]),
                        *width as usize,
                    ))
                })
                .collect::<Vec<_>>(),
        )
    });

    let table = Table::new(rows, widths.iter().copied().map(Constraint::Length))
        .header(header)
        .column_spacing(COLUMN_SPACING)
        .row_highlight_style(Style::default().bg(theme::SELECTION))
        .highlight_symbol(Span::styled(MARKER, Style::default().fg(theme::UV)))
        .highlight_spacing(HighlightSpacing::Always);

    let state = (spec.table_state)(app);
    frame.render_stateful_widget(table, body, state);

    let list = Rect {
        y: body.y + 1,
        height: body.height.saturating_sub(1),
        ..body
    };
    ui::scrollbar(frame, list, loaded, state.offset());
}
