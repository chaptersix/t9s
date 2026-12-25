use ratatui::layout::{Constraint, Layout};
use ratatui::style::{Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Cell, Row, Table};
use ratatui::Frame;

use ratatui::layout::Rect;

use crate::app::App;
use crate::theme;
use crate::widgets::ui;

pub fn render(app: &mut App, frame: &mut Frame, area: Rect) {
    let count = app.namespaces.len().max(1) as u16;
    let inner = ui::modal(frame, area, 56, count.saturating_add(6));
    let [title, top_rule, list, bottom_rule, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);

    frame.render_widget(Line::from(ui::strong("Switch namespace")), ui::inset(title));
    ui::rule(frame, top_rule);

    let rows = app.namespaces.iter().map(|ns| {
        let current = if ns.name == app.namespace {
            "current "
        } else {
            ""
        };
        Row::new([
            Cell::from(format!(" {}", ns.name)),
            Cell::from(Line::from(current).right_aligned()),
        ])
    });
    let table = Table::new(rows, [Constraint::Fill(1), Constraint::Length(8)])
        .style(Style::default().fg(theme::current().text_dim))
        .row_highlight_style(
            Style::default()
                .fg(theme::current().on(theme::current().accent))
                .bg(theme::current().accent)
                .add_modifier(Modifier::BOLD),
        );
    frame.render_stateful_widget(table, list, &mut app.namespace_selector_state);

    ui::rule(frame, bottom_rule);
    let footer = ui::inset(footer);
    frame.render_widget(
        ui::footer_hints(&[("Cancel", "Esc"), ("Switch", "↵")], footer.width),
        footer,
    );
}
