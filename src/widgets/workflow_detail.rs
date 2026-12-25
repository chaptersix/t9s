use chrono::Utc;
use ratatui::layout::Rect;
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, LoadState};
use crate::domain::{FailureInfo, HistoryEvent, WorkflowDetail};
use crate::kinds::{detail_tabs_for_kind, workflow_status, KindId};
use crate::theme;
use crate::widgets::{detail as layout, ui};

const TAB_SUMMARY: usize = 0;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let Some(detail) = &app.selected_workflow else {
        layout::loading(frame, area, "Loading workflow…");
        return;
    };
    let wf = &detail.summary;

    let area = layout::header(
        frame,
        area,
        "Workflows",
        &wf.workflow_id,
        workflow_status(&wf.status),
        &wf.workflow_type,
    );
    let (main, side) = if app.workflow_detail_tab == TAB_SUMMARY {
        layout::split(area)
    } else {
        (area, None)
    };

    let tabs = detail_tabs_for_kind(KindId::WorkflowExecution).unwrap_or(&[]);
    let title = ui::tabs(tabs, app.workflow_detail_tab, main.width.saturating_sub(4));
    let body = ui::titled_panel(frame, main, title, Line::default());
    match app.workflow_detail_tab {
        TAB_SUMMARY => ui::scroll_body(app, frame, body, summary(detail, body.width)),
        1 => ui::scroll_body(app, frame, body, io(detail, body.width)),
        2 => render_history(app, frame, body),
        3 => render_pending(app, detail, frame, body),
        4 => layout::task_queue(app, frame, body, &app.task_queue_detail),
        _ => {}
    }

    if let Some([top, bottom]) = side {
        layout::side_panel(frame, top, ui::section("Input"), |w| {
            ui::json(detail.input.as_ref(), w)
        });
        match &detail.failure {
            Some(f) => layout::side_panel(frame, bottom, failure_title(), |w| failure(f, w)),
            None => layout::side_panel(frame, bottom, ui::section("Output"), |w| {
                ui::json(detail.output.as_ref(), w)
            }),
        }
    }
}

fn summary(detail: &WorkflowDetail, width: u16) -> Vec<Line<'static>> {
    let wf = &detail.summary;
    let elapsed = wf.close_time.unwrap_or_else(Utc::now) - wf.start_time;

    let mut lines = ui::field("Workflow ID", &wf.workflow_id, width);
    lines.extend(ui::field("Run ID", &wf.run_id, width));
    lines.extend(ui::field("Type", &wf.workflow_type, width));
    lines.extend(ui::field("Task queue", &wf.task_queue, width));
    lines.push(Line::default());
    lines.extend(ui::field_spans(
        "Status",
        workflow_status(&wf.status),
        width,
    ));
    lines.extend(ui::timestamp_field("Started", Some(wf.start_time), width));
    lines.extend(ui::timestamp_field("Closed", wf.close_time, width));
    lines.extend(ui::field("Duration", &ui::duration(elapsed), width));
    lines.push(Line::default());
    lines.extend(ui::field(
        "History events",
        &detail.history_length.to_string(),
        width,
    ));
    lines.extend(ui::field(
        "Pending activities",
        &detail.pending_activities.len().to_string(),
        width,
    ));
    lines
}

fn io(detail: &WorkflowDetail, width: u16) -> Vec<Line<'static>> {
    let mut lines = vec![ui::section("Input")];
    lines.extend(ui::json(detail.input.as_ref(), width));
    lines.push(Line::default());
    if let Some(f) = &detail.failure {
        lines.push(failure_title());
        lines.extend(failure(f, width));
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

fn failure(failure: &FailureInfo, width: u16) -> Vec<Line<'static>> {
    let width = width as usize;
    let mut lines: Vec<Line> = ui::wrap(&failure.message, width)
        .into_iter()
        .map(|c| Line::from(ui::text(c)))
        .collect();
    if !failure.failure_type.is_empty() {
        lines.push(Line::from(ui::muted(failure.failure_type.clone())));
    }
    if let Some(trace) = failure.stack_trace.as_ref().filter(|t| !t.is_empty()) {
        lines.push(Line::default());
        lines.extend(
            ui::wrap(trace, width)
                .into_iter()
                .map(|c| Line::from(ui::muted(c))),
        );
    }
    lines
}

fn render_history(app: &App, frame: &mut Frame, area: Rect) {
    match &app.workflow_history {
        LoadState::Loaded(events) => {
            ui::scroll_body(app, frame, area, history(events, area.width));
        }
        LoadState::Error(err) => ui::placeholder(frame, area, "Couldn't load history", err),
        LoadState::Loading | LoadState::NotLoaded => {
            ui::placeholder(frame, area, "Loading history…", "");
        }
    }
}

/// A timeline: each event is a node, its attributes hang off a rule beneath it.
fn history(events: &[HistoryEvent], width: u16) -> Vec<Line<'static>> {
    const GUTTER: usize = 8; // "  id  │ "
    let Some(start) = events.first().map(|e| e.timestamp) else {
        return vec![Line::from(ui::muted("No events"))];
    };
    let width = width as usize;
    let show_clock = width >= 80;

    let mut lines = Vec::new();
    let mut has_details = false;
    for event in events {
        has_details = event.details.as_object().is_some_and(|d| !d.is_empty());
        let mut right = format!("+{}", ui::duration(event.timestamp - start));
        if show_clock {
            let clock = event.timestamp.with_timezone(&chrono::Local);
            right = format!("{}  {right:>8}", clock.format("%H:%M:%S"));
        }
        if width < 44 {
            right.clear(); // In a narrow split the event name needs the room
        }
        let name_width = width.saturating_sub(GUTTER + right.chars().count() + 2);
        let name = ui::fit(&humanize(&event.event_type), name_width);
        lines.push(Line::from(vec![
            ui::muted(format!("{:>4}  ", event.event_id)),
            Span::styled("● ", Style::default().fg(event_color(&event.event_type))),
            // Workflow tasks are bookkeeping; let the events people look for stand out
            if event.event_type.starts_with("WorkflowTask") {
                ui::muted(name)
            } else {
                ui::text(name)
            },
            ui::muted(format!("  {right}")),
        ]));

        for (key, value) in event.details.as_object().into_iter().flatten() {
            let value = match value {
                serde_json::Value::String(s) => s.clone(),
                other => serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string()),
            };
            let label = format!("{key}  ");
            let indent = label.chars().count();
            let room = width.saturating_sub(GUTTER + indent).max(8);
            for (i, chunk) in ui::wrap(&value, room).into_iter().enumerate() {
                let label = if i == 0 {
                    label.clone()
                } else {
                    " ".repeat(indent)
                };
                lines.push(Line::from(vec![rail(), ui::muted(label), ui::dim(chunk)]));
            }
        }
        // Events without attributes stack tightly; the rest get a gap below
        if has_details {
            lines.push(Line::from(rail()));
        }
    }
    if has_details {
        lines.pop(); // The rail doesn't continue past the last event
    }
    lines
}

fn rail() -> Span<'static> {
    Span::styled("      │ ", Style::default().fg(theme::current().line))
}

/// `ActivityTaskScheduled` -> `Activity Task Scheduled`
fn humanize(event_type: &str) -> String {
    let mut out = String::with_capacity(event_type.len() + 4);
    let mut previous_lower = false;
    for c in event_type.chars() {
        if c.is_uppercase() && previous_lower {
            out.push(' ');
        }
        previous_lower = c.is_lowercase();
        out.push(c);
    }
    out
}

fn event_color(event_type: &str) -> Color {
    if event_type.contains("Failed") {
        theme::current().red
    } else if event_type.contains("TimedOut") {
        theme::current().orange
    } else if event_type.contains("Cancel") || event_type.contains("Terminated") {
        theme::current().yellow
    } else if event_type.starts_with("WorkflowTask") {
        theme::current().line
    } else if event_type.contains("Completed") || event_type.contains("Fired") {
        theme::current().green
    } else if event_type.contains("Started") {
        theme::current().blue
    } else {
        theme::current().text_muted
    }
}

fn render_pending(app: &App, detail: &WorkflowDetail, frame: &mut Frame, area: Rect) {
    if detail.pending_activities.is_empty() {
        ui::placeholder(frame, area, "No pending activities", "");
        return;
    }

    let mut lines = Vec::new();
    for activity in &detail.pending_activities {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        // A retrying activity is the usual reason to be on this tab
        let color = if activity.attempt > 1 {
            theme::current().yellow
        } else {
            theme::current().blue
        };
        lines.push(ui::truncate(
            Line::from(vec![
                Span::styled("● ", Style::default().fg(color)),
                ui::text(activity.activity_type.clone()),
                ui::muted(format!(
                    "   {}   attempt {}   ID {}",
                    humanize(activity.state.as_str()).to_lowercase(),
                    activity.attempt,
                    activity.activity_id
                )),
            ]),
            area.width as usize,
        ));
        if let Some(message) = activity
            .last_failure_message
            .as_ref()
            .filter(|m| !m.is_empty())
        {
            let room = (area.width as usize).saturating_sub(2);
            lines.extend(
                ui::wrap(message, room)
                    .into_iter()
                    .map(|c| Line::from(vec![Span::raw("  "), ui::dim(c)])),
            );
        }
    }
    ui::scroll_body(app, frame, area, lines);
}

#[cfg(test)]
mod tests {
    use super::humanize;

    #[test]
    fn humanize_splits_words_but_not_acronyms() {
        assert_eq!(humanize("ActivityTaskScheduled"), "Activity Task Scheduled");
        assert_eq!(humanize("TimerFired"), "Timer Fired");
        assert_eq!(humanize("already split"), "already split");
    }
}
