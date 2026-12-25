//! Layout shared by the detail views.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, LoadState};
use crate::domain::TaskQueueInfo;
use crate::widgets::ui;

/// Below this the summary is a single column.
const SPLIT_WIDTH: u16 = 104;

/// `Workflows › id   ● Running        Type`. Returns the area left for panels.
pub fn header(
    frame: &mut Frame,
    area: Rect,
    parent: &str,
    id: &str,
    status: Vec<Span<'static>>,
    kind: &str,
) -> Rect {
    // Breathing room below the top bar, when there is room to breathe
    let gap = if area.height >= 24 { 1 } else { 0 };
    let [_, head, body] = Layout::vertical([
        Constraint::Length(gap),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(area);
    let head = ui::inset(head);

    // Shorten the ID before the status: state is what people glance at
    let status_width: usize = status.iter().map(Span::width).sum();
    let mut prefix = format!("{parent} › ");
    if head.width < 60 {
        prefix.clear(); // The top bar already names the view
    }
    let room = (head.width as usize).saturating_sub(prefix.chars().count() + status_width + 3);
    let mut left = vec![ui::muted(prefix)];
    left.extend(ui::truncate(Line::from(ui::strong(id)), room).spans);
    left.push(Span::raw("   "));
    left.extend(status);
    ui::split_line(frame, head, Line::from(left), Line::from(ui::muted(kind)));
    body
}

pub fn loading(frame: &mut Frame, area: Rect, message: &str) {
    let inner = ui::panel(frame, area);
    ui::placeholder(frame, inner, message, "");
}

/// Arrange the summary and two side panels to suit the pane: side panels stacked
/// when it is tall, in a row when it is short and wide, and left out when it is narrow.
pub fn split(area: Rect) -> (Rect, Option<[Rect; 2]>) {
    if area.width < SPLIT_WIDTH || area.height < 7 {
        return (area, None);
    }
    if area.height < 16 {
        let [main, top, bottom] = Layout::horizontal([
            Constraint::Fill(4),
            Constraint::Fill(3),
            Constraint::Fill(3),
        ])
        .areas(area);
        return (main, Some([top, bottom]));
    }
    let [main, side] =
        Layout::horizontal([Constraint::Percentage(58), Constraint::Fill(1)]).areas(area);
    let side = Layout::vertical([Constraint::Fill(1), Constraint::Fill(1)]).areas(side);
    (main, Some(side))
}

/// A read-only side panel. Says so when the content continues past its last row.
pub fn side_panel(
    frame: &mut Frame,
    area: Rect,
    title: Line<'static>,
    lines: impl Fn(u16) -> Vec<Line<'static>>,
) {
    let body = ui::titled_panel(frame, area, title, Line::default());
    let lines = lines(body.width);
    if lines.len() > body.height as usize {
        let title_row = Rect {
            y: body.y.saturating_sub(if area.height >= 9 { 2 } else { 1 }),
            height: 1,
            ..body
        }
        .intersection(area);
        frame.render_widget(
            Line::from(ui::muted("l for more")).right_aligned(),
            title_row,
        );
    }
    for (row, line) in body.rows().zip(lines) {
        frame.render_widget(line, row);
    }
}

pub fn task_queue(app: &App, frame: &mut Frame, area: Rect, state: &LoadState<TaskQueueInfo>) {
    match state {
        LoadState::Loaded(tq) => {
            ui::scroll_body(app, frame, area, ui::task_queue(tq, area.width));
        }
        LoadState::Error(err) => ui::placeholder(frame, area, "Couldn't load task queue", err),
        LoadState::Loading | LoadState::NotLoaded => {
            ui::placeholder(frame, area, "Loading task queue…", "");
        }
    }
}
