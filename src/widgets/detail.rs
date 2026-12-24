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
    let prefix = format!("{parent} › ");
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

/// On wide terminals, the summary with two side panels; otherwise one full-width panel.
pub fn split(area: Rect) -> (Rect, Option<[Rect; 2]>) {
    if area.width < SPLIT_WIDTH || area.height < 14 {
        return (area, None);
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
    let lines = lines(area.width.saturating_sub(4));
    // Borders, title and the blank row beneath it
    let overflows = lines.len() > area.height.saturating_sub(4) as usize;
    let more = if overflows { "l for more" } else { "" };
    let body = ui::titled_panel(frame, area, title, Line::from(ui::muted(more)));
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
