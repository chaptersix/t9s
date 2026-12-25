use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, ConnectionStatus, View};
use crate::kinds::{registry, KindId};
use crate::theme;
use crate::widgets::ui;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let status = status(app, area.width as usize / 2);
    let mut left = tabs(app, true);
    if left.width() + status.width() + 2 > area.width as usize {
        left = tabs(app, false);
    }
    ui::split_line(frame, area, left, status);
}

/// The view switcher. In short form only the active view keeps its name.
fn tabs(app: &App, full: bool) -> Line<'static> {
    let (View::Collection(current) | View::Detail(current)) = app.view;
    let mut spans = Vec::new();
    if full {
        spans.push(ui::strong("t9s"));
        spans.push(Span::raw("  "));
    }
    for (i, spec) in registry().iter().enumerate() {
        if spec.id == KindId::ActivityExecution && !app.activities_supported {
            continue;
        }
        let key = i + 1;
        if spec.id == current {
            let pill = Style::default().bg(theme::current().raised);
            spans.push(ui::muted(format!(" {key} ")).patch_style(pill));
            spans.push(ui::strong(format!("{} ", spec.label)).patch_style(pill));
        } else {
            spans.push(ui::muted(format!(" {key} ")));
            if full {
                spans.push(ui::dim(format!("{} ", spec.label)));
            }
        }
    }
    Line::from(spans)
}

/// Silent when all is well: a dot and the namespace. Words appear only when something is off.
fn status(app: &App, max_width: usize) -> Line<'static> {
    let (dot, color, mut note) = match &app.connection_status {
        ConnectionStatus::Connected => ("●", theme::current().green, None),
        ConnectionStatus::Connecting => {
            ("◌", theme::current().yellow, Some("connecting".to_string()))
        }
        ConnectionStatus::Disconnected => (
            "○",
            theme::current().text_muted,
            Some("disconnected".to_string()),
        ),
        ConnectionStatus::Error(_) => (
            "●",
            theme::current().red,
            Some("connection error".to_string()),
        ),
    };
    if !app.polling_enabled {
        note = Some("paused".to_string());
    } else if app.error_count > 0 {
        note = Some(format!("retry every {}s", app.polling_interval.as_secs()));
    }

    let mut spans = Vec::new();
    if let Some(note) = note {
        spans.push(ui::muted(format!("{note}   ")));
    }
    spans.push(Span::styled(format!("{dot} "), Style::default().fg(color)));
    spans.push(ui::dim(app.namespace.clone()));
    ui::truncate(Line::from(spans), max_width)
}
