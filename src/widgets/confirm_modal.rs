use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::{ConfirmAction, OperationTarget};
use crate::kinds::{operation_spec, OperationId};
use crate::theme;
use crate::widgets::ui;

pub fn render(action: &ConfirmAction, frame: &mut Frame, area: Rect) {
    let ConfirmAction::Operation(confirm) = action;
    let label = operation_spec(confirm.kind, confirm.op)
        .map(|op| op.label)
        .unwrap_or("Continue");
    let (id, run_id) = match &confirm.target {
        OperationTarget::Workflow {
            workflow_id,
            run_id,
        } => (workflow_id, run_id.as_deref()),
        OperationTarget::Schedule { schedule_id } => (schedule_id, None),
        OperationTarget::ActivityExecution {
            activity_id,
            run_id,
        } => (activity_id, Some(run_id.as_str())),
    };

    let width = 64.min(area.width.saturating_sub(4));
    let text_width = width.saturating_sub(4) as usize;
    let mut lines = vec![Line::from(ui::strong(format!("{label}?"))), Line::default()];
    lines.extend(
        ui::wrap(id, text_width)
            .into_iter()
            .map(|c| Line::from(ui::text(c))),
    );
    if let Some(run_id) = run_id {
        lines.push(Line::from(ui::muted(format!("Run {run_id}"))));
    }
    lines.push(Line::from(ui::muted(consequence(confirm.op))));
    lines.push(Line::default());

    let inner = ui::inset(ui::modal(frame, area, width, lines.len() as u16 + 3));
    let body = Rect {
        height: inner.height.saturating_sub(1),
        ..inner
    };
    frame.render_widget(Paragraph::new(lines), body);

    // Red is reserved for what can't be undone
    let color = if is_destructive(confirm.op) {
        theme::current().red
    } else {
        theme::current().accent_text
    };
    let mut buttons = ui::key_hint("Keep", "Esc");
    buttons.push(Span::raw("   "));
    buttons.push(Span::styled(
        format!(" {label} ↵ "),
        Style::default()
            .fg(theme::current().on(color))
            .bg(color)
            .add_modifier(Modifier::BOLD),
    ));
    let footer = Rect {
        y: inner.bottom().saturating_sub(1),
        height: inner.height.min(1),
        ..inner
    };
    frame.render_widget(Line::from(buttons).right_aligned(), footer);
}

fn is_destructive(op: OperationId) -> bool {
    matches!(
        op,
        OperationId::TerminateWorkflow
            | OperationId::DeleteSchedule
            | OperationId::TerminateActivityExecution
            | OperationId::DeleteActivityExecution
    )
}

fn consequence(op: OperationId) -> &'static str {
    match op {
        OperationId::CancelWorkflow => "The workflow can clean up before it closes.",
        OperationId::CancelActivityExecution => "The activity is asked to stop.",
        OperationId::TerminateWorkflow | OperationId::TerminateActivityExecution => {
            "Stops immediately, without cleanup. This can't be undone."
        }
        OperationId::DeleteSchedule | OperationId::DeleteActivityExecution => {
            "This can't be undone."
        }
        OperationId::TriggerSchedule => "Runs the schedule's action once, now.",
        OperationId::PauseSchedule => "Pauses or resumes future runs.",
    }
}
