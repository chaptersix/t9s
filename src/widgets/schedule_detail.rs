use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::Frame;

use crate::app::App;
use crate::kinds::schedule_status;
use crate::widgets::{detail, ui};

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let Some(schedule) = &app.selected_schedule else {
        detail::loading(frame, area, "Loading schedule…");
        return;
    };

    let area = detail::header(
        frame,
        area,
        "Schedules",
        &schedule.schedule_id,
        schedule_status(&schedule.state),
        &schedule.workflow_type,
    );
    let body = ui::titled_panel(frame, area, ui::section("Summary"), Line::default());
    let width = body.width;

    let mut lines = ui::field("Schedule ID", &schedule.schedule_id, width);
    lines.extend(ui::field("Workflow type", &schedule.workflow_type, width));
    lines.extend(ui::field_spans(
        "Status",
        schedule_status(&schedule.state),
        width,
    ));
    if !schedule.spec_description.is_empty() {
        lines.extend(ui::field("Spec", &schedule.spec_description, width));
    }
    lines.push(Line::default());
    lines.extend(ui::timestamp_field("Next run", schedule.next_run, width));
    lines.extend(ui::field(
        "Recent runs",
        &schedule.recent_action_count.to_string(),
        width,
    ));
    if !schedule.notes.is_empty() {
        lines.push(Line::default());
        lines.extend(ui::field("Notes", &schedule.notes, width));
    }
    ui::scroll_body(app, frame, body, lines);
}
