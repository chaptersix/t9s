pub mod activity_execution_detail;
pub mod collection;
pub mod command_input;
pub mod confirm_modal;
pub mod detail;
pub mod error_toast;
pub mod footer;
pub mod help_overlay;
pub mod namespace_selector;
pub mod schedule_detail;
pub mod tab_bar;
pub mod theme_picker;
pub mod ui;
pub mod workflow_detail;

use ratatui::layout::{Constraint, Layout};
use ratatui::style::Style;
use ratatui::widgets::Block;
use ratatui::Frame;

use crate::app::{App, InputMode, Overlay, View};
use crate::kinds::detail_spec;
use crate::theme;

/// Draw the whole application.
pub fn render(app: &mut App, frame: &mut Frame) {
    let area = frame.area();
    frame.render_widget(
        Block::default().style(
            Style::default()
                .bg(theme::current().chrome)
                .fg(theme::current().text),
        ),
        area,
    );

    let [top, content, bottom] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Fill(1),
        // Key hints are worth a row only while there are rows to spare
        Constraint::Length(if area.height >= 8 { 1 } else { 0 }),
    ])
    .areas(area);

    tab_bar::render(app, frame, ui::inset(top));
    match app.view {
        View::Collection(kind) => collection::render(app, frame, content, kind),
        View::Detail(kind) => {
            if let Some(spec) = detail_spec(kind) {
                (spec.render)(app, frame, content);
            }
        }
    }
    footer::render(app, frame, ui::inset(bottom));

    match &app.overlay {
        Overlay::Help => help_overlay::render(&app.view, frame, area),
        Overlay::Confirm(action) => confirm_modal::render(action, frame, area),
        Overlay::NamespaceSelector => namespace_selector::render(app, frame, area),
        Overlay::ThemePicker => theme_picker::render(app, frame, area),
        Overlay::None => {}
    }
    match app.input_mode {
        InputMode::Command => command_input::render_command_modal(app, frame, area),
        InputMode::Search => command_input::render_search_modal(app, frame, area),
        _ => {}
    }

    error_toast::render(app, frame, area);
}

#[cfg(test)]
mod snapshots;
#[cfg(test)]
mod tests;
