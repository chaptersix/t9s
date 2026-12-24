use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, ConnectionStatus, View};
use crate::kinds::{registry, KindId};
use crate::theme;
use crate::widgets::ui;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let (View::Collection(current) | View::Detail(current)) = app.view;

    let mut left = vec![ui::strong("t9s"), Span::raw("  ")];
    for (i, spec) in registry().iter().enumerate() {
        if spec.id == KindId::ActivityExecution && !app.activities_supported {
            continue;
        }
        let key = i + 1;
        if spec.id == current {
            let pill = Style::default().bg(theme::RAISED);
            left.push(ui::muted(format!(" {key} ")).patch_style(pill));
            left.push(ui::strong(format!("{} ", spec.label)).patch_style(pill));
        } else {
            left.push(ui::muted(format!(" {key} ")));
            left.push(ui::dim(format!("{} ", spec.label)));
        }
    }

    ui::split_line(frame, area, Line::from(left), status(app));
}

/// Silent when all is well: a dot and the namespace. Words appear only when something is off.
fn status(app: &App) -> Line<'static> {
    let (dot, color, mut note) = match &app.connection_status {
        ConnectionStatus::Connected => ("●", theme::GREEN, None),
        ConnectionStatus::Connecting => ("◌", theme::YELLOW, Some("connecting".to_string())),
        ConnectionStatus::Disconnected => {
            ("○", theme::TEXT_MUTED, Some("disconnected".to_string()))
        }
        ConnectionStatus::Error(_) => ("●", theme::RED, Some("connection error".to_string())),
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
    Line::from(spans)
}
