use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Block;
use ratatui::Frame;

use crate::app::{App, View};
use crate::input::commands::{palette_matches, COMMANDS};
use crate::kinds::KindId;
use crate::theme;
use crate::widgets::ui;

const WIDTH: u16 = 64;

pub fn render_command_modal(app: &App, frame: &mut Frame, area: Rect) {
    // Sized for the full list, so the palette doesn't jump while filtering
    let inner = ui::modal(frame, area, WIDTH, COMMANDS.len() as u16 + 6);
    let [input, top_rule, list, bottom_rule, footer] = modal_rows(inner);

    frame.render_widget(
        ui::input_line(":", &app.input_buffer, "Run a command…", input.width),
        input,
    );
    ui::rule(frame, top_rule);

    let matches = palette_matches(&app.input_buffer);
    let mut hints = vec![("Run", "↵")];
    if matches.is_empty() {
        // Past the command name: show how to finish the line instead of a list
        let name = app.input_buffer.split_whitespace().next().unwrap_or("");
        let hint = COMMANDS
            .iter()
            .find(|c| c.name == name || c.aliases.contains(&name))
            .map(|c| c.usage.unwrap_or(c.description))
            .unwrap_or("No matching commands");
        frame.render_widget(
            ui::truncate(Line::from(ui::muted(hint)), list.width as usize),
            row(ui::inset(list), 0),
        );
    } else {
        let selected = app.palette_index.min(matches.len() - 1);
        let skip = (selected + 1).saturating_sub(list.height as usize);
        for (i, cmd) in matches.iter().enumerate().skip(skip) {
            let y = (i - skip) as u16;
            if y >= list.height {
                break;
            }
            let area = row(list, y);
            let alias = cmd.aliases.first().copied().unwrap_or("");
            let mut title = ui::text(cmd.description);
            let mut shortcut = ui::muted(format!(":{alias}"));
            if i == selected {
                frame.render_widget(
                    Block::default().style(Style::default().bg(theme::current().accent)),
                    area,
                );
                let on_accent = Style::default().fg(theme::current().on(theme::current().accent));
                title = ui::strong(cmd.description).patch_style(on_accent);
                shortcut = ui::text(format!(":{alias}")).patch_style(on_accent);
            }
            ui::split_line(
                frame,
                ui::inset(area),
                Line::from(title),
                Line::from(shortcut),
            );
        }
        hints = vec![("Select", "↑↓"), ("Complete", "Tab"), ("Run", "↵")];
    }

    ui::rule(frame, bottom_rule);
    frame.render_widget(ui::footer_hints(&hints, footer.width), footer);
}

pub fn render_search_modal(app: &App, frame: &mut Frame, area: Rect) {
    let (View::Collection(kind) | View::Detail(kind)) = app.view;
    let examples = search_examples(kind);
    let inner = ui::modal(frame, area, WIDTH, examples.len() as u16 + 7);
    let [input, top_rule, list, bottom_rule, footer] = modal_rows(inner);

    let placeholder = format!("Filter {}…", kind.label().to_lowercase());
    frame.render_widget(
        ui::input_line("/", &app.input_buffer, &placeholder, input.width),
        input,
    );
    ui::rule(frame, top_rule);

    let list = ui::inset(list);
    let lines = std::iter::once(Line::from(ui::muted("Visibility query, for example")))
        .chain(examples.iter().map(|e| Line::from(ui::dim(*e))));
    for (y, line) in lines.enumerate().take(list.height as usize) {
        frame.render_widget(line, row(list, y as u16));
    }

    ui::rule(frame, bottom_rule);
    let apply = if app.input_buffer.is_empty() {
        "Clear filter"
    } else {
        "Apply"
    };
    frame.render_widget(
        ui::footer_hints(&[("Cancel", "Esc"), (apply, "↵")], footer.width),
        footer,
    );
}

fn modal_rows(inner: Rect) -> [Rect; 5] {
    let [input, top, list, bottom, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    [ui::inset(input), top, list, bottom, ui::inset(footer)]
}

/// The `y`th row of `area`, or an empty rect once it runs past the bottom.
fn row(area: Rect, y: u16) -> Rect {
    Rect {
        y: area.y + y,
        height: 1,
        ..area
    }
    .intersection(area)
}

fn search_examples(kind: KindId) -> &'static [&'static str] {
    match kind {
        KindId::Schedule => &[
            "TemporalSchedulePaused = true",
            "ScheduleId = 'nightly-reconcile'",
            "WorkflowType = 'SyncWorkflow'",
        ],
        KindId::WorkflowExecution => &[
            "WorkflowType = 'MyWorkflow'",
            "ExecutionStatus = 'Running'",
            "WorkflowId = 'order-123'",
        ],
        KindId::ActivityExecution => &[
            "ActivityType = 'MyActivity'",
            "ExecutionStatus = 'Running'",
            "ActivityId = 'thumbnail-1'",
        ],
    }
}
