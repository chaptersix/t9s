use ratatui::layout::{Constraint, Flex, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Cell, HighlightSpacing, Row, Table};
use ratatui::Frame;

use crate::app::App;
use crate::kinds::{collection_spec, Column, KindId};
use crate::theme;
use crate::widgets::ui;

/// Every list leads with its status column.
const STATUS: usize = 0;
const COLUMN_SPACING: u16 = 2;
/// Below this, status is its glyph alone.
const GLYPH_STATUS_WIDTH: u16 = 56;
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
            Style::default().fg(theme::current().accent_text),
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
    let glyph_status = body.width < GLYPH_STATUS_WIDTH;
    let constraints = visible.iter().map(|(i, column)| {
        if *i == STATUS && glyph_status {
            Constraint::Length(1)
        } else {
            column.width
        }
    });
    let widths: Vec<u16> = Layout::horizontal(constraints)
        .flex(Flex::Start)
        .spacing(COLUMN_SPACING)
        .split(columns_area)
        .iter()
        .map(|r| r.width)
        .collect();

    let header = Row::new(visible.iter().map(|(i, column)| {
        let hidden = *i == STATUS && glyph_status;
        Cell::from(ui::muted(if hidden { "" } else { column.label }))
    }));
    let rows = rows.into_iter().map(|mut cells| {
        if glyph_status {
            cells[STATUS].spans.truncate(1);
            if let Some(glyph) = cells[STATUS].spans.first_mut() {
                glyph.content = glyph.content.trim_end().to_string().into();
            }
        }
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
        .column_spacing(COLUMN_SPACING)
        .row_highlight_style(Style::default().bg(theme::current().selection))
        .highlight_symbol(Span::styled(
            MARKER,
            Style::default().fg(theme::current().accent),
        ))
        .highlight_spacing(HighlightSpacing::Always);

    // Labels are the first thing to give up when only a few rows are left
    let header_height = if body.height >= 5 { 1 } else { 0 };
    let table = if header_height > 0 {
        table.header(header)
    } else {
        table
    };
    let list = Rect {
        y: body.y + header_height,
        height: body.height - header_height,
        ..body
    };
    app.viewport_height.set(list.height);

    let state = (spec.table_state)(app);
    frame.render_stateful_widget(table, body, state);
    ui::scrollbar(frame, list, loaded, state.offset());
}
