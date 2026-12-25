use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, LoadState};
use crate::domain::ActivityExecutionDetail;
use crate::kinds::{activity_status, detail_tabs_for_kind, KindId};
use crate::theme;
use crate::widgets::{detail as layout, ui};

const TAB_SUMMARY: usize = 0;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let detail = match &app.activity_execution_detail {
        LoadState::Loaded(d) => d,
        LoadState::Loading | LoadState::NotLoaded => {
            layout::loading(frame, area, "Loading activity…");
            return;
        }
        LoadState::Error(err) => {
            let inner = ui::panel(frame, area);
            ui::placeholder(frame, inner, "Couldn't load activity", err);
            return;
        }
    };
    let act = &detail.summary;

    let area = layout::header(
        frame,
        area,
        "Activities",
        &act.activity_id,
        activity_status(&act.status),
        &act.activity_type,
    );
    let (main, side) = if app.activity_detail_tab == TAB_SUMMARY {
        layout::split(area)
    } else {
        (area, None)
    };

    let tabs = detail_tabs_for_kind(KindId::ActivityExecution).unwrap_or(&[]);
    let title = ui::tabs(tabs, app.activity_detail_tab, main.width.saturating_sub(4));
    let body = ui::titled_panel(frame, main, title, Line::default());
    match app.activity_detail_tab {
        TAB_SUMMARY => ui::scroll_body(app, frame, body, summary(detail, body.width)),
        1 => ui::scroll_body(app, frame, body, io(detail, body.width)),
        2 => layout::task_queue(app, frame, body, &app.activity_execution_task_queue),
        _ => {}
    }

    if let Some([top, bottom]) = side {
        layout::side_panel(frame, top, ui::section("Input"), |w| {
            ui::json(detail.input.as_ref(), w)
        });
        match &detail.failure {
            Some(f) => layout::side_panel(frame, bottom, failure_title(), |w| ui::json(Some(f), w)),
            None => layout::side_panel(frame, bottom, ui::section("Output"), |w| {
                ui::json(detail.output.as_ref(), w)
            }),
        }
    }
}

fn summary(detail: &ActivityExecutionDetail, width: u16) -> Vec<Line<'static>> {
    let act = &detail.summary;
    let mut lines = ui::field("Activity ID", &act.activity_id, width);
    lines.extend(ui::field("Run ID", &act.run_id, width));
    lines.extend(ui::field("Type", &act.activity_type, width));
    lines.extend(ui::field("Task queue", &act.task_queue, width));
    if let Some(deployment) = &detail.deployment_info {
        lines.extend(ui::field("Deployment", deployment, width));
    }
    lines.push(Line::default());
    lines.extend(ui::field_spans(
        "Status",
        activity_status(&act.status),
        width,
    ));
    lines.extend(ui::field("Attempt", &detail.attempt.to_string(), width));
    lines.extend(ui::field("Retry state", &detail.retry_state, width));
    if let Some(message) = &detail.last_failure_message {
        lines.extend(ui::field("Last failure", message, width));
    }
    lines.push(Line::default());
    lines.extend(ui::timestamp_field("Scheduled", act.schedule_time, width));
    lines.extend(ui::timestamp_field(
        "Last started",
        detail.last_started_time,
        width,
    ));
    lines.extend(ui::timestamp_field(
        "Last heartbeat",
        detail.last_heartbeat_time,
        width,
    ));
    lines.extend(ui::timestamp_field("Closed", act.close_time, width));
    lines.push(Line::default());
    lines.push(ui::section("Timeouts"));
    for (label, timeout) in [
        ("Schedule to close", detail.schedule_to_close_timeout),
        ("Start to close", detail.start_to_close_timeout),
        ("Heartbeat", detail.heartbeat_timeout),
    ] {
        lines.extend(ui::field(label, &format_timeout(timeout), width));
    }
    lines
}

fn io(detail: &ActivityExecutionDetail, width: u16) -> Vec<Line<'static>> {
    let mut lines = vec![ui::section("Input")];
    lines.extend(ui::json(detail.input.as_ref(), width));
    lines.push(Line::default());
    if detail.failure.is_some() {
        lines.push(failure_title());
        lines.extend(ui::json(detail.failure.as_ref(), width));
    } else {
        lines.push(ui::section("Output"));
        lines.extend(ui::json(detail.output.as_ref(), width));
    }
    lines
}

fn failure_title() -> Line<'static> {
    Line::from(vec![
        Span::styled("✗ ", Style::default().fg(theme::current().red)),
        ui::strong("Failure"),
    ])
}

fn format_timeout(d: Option<std::time::Duration>) -> String {
    d.filter(|d| !d.is_zero())
        .and_then(|d| chrono::Duration::from_std(d).ok())
        .map(ui::duration)
        .unwrap_or_default()
}
