use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::text::Line;
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::View;
use crate::kinds::{detail_tabs_for_kind, kind_spec, KindId};
use crate::widgets::ui;

const COLUMN_WIDTH: u16 = 40;

pub fn render(view: &View, frame: &mut Frame, area: Rect) {
    let (left, right) = bindings(view);
    let two_columns = area.width >= COLUMN_WIDTH * 2 + 10;

    let title = |frame: &mut Frame, area: Rect| {
        ui::split_line(
            frame,
            area,
            Line::from(ui::strong("Keyboard shortcuts")),
            Line::from(ui::key_hint("Close", "Esc")),
        );
    };

    if two_columns {
        let height = left.len().max(right.len()) as u16 + 4;
        let inner = ui::inset(ui::modal(frame, area, COLUMN_WIDTH * 2 + 6, height));
        let [head, _, body] = split(inner);
        title(frame, head);
        let [a, _, b] = Layout::horizontal([
            Constraint::Fill(1),
            Constraint::Length(2),
            Constraint::Fill(1),
        ])
        .areas(body);
        frame.render_widget(Paragraph::new(left), a);
        frame.render_widget(Paragraph::new(right), b);
    } else {
        // What you can do here first: that's what a short terminal should keep
        let mut lines = right;
        lines.push(Line::default());
        lines.extend(left);
        let height = lines.len() as u16 + 4;
        let inner = ui::inset(ui::modal(frame, area, COLUMN_WIDTH + 6, height));
        let [head, _, body] = split(inner);
        title(frame, head);
        frame.render_widget(Paragraph::new(lines), body);
    }
}

fn split(inner: Rect) -> [Rect; 3] {
    Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
    ])
    .areas(inner)
}

/// General navigation, and what applies to the current view.
fn bindings(view: &View) -> (Vec<Line<'static>>, Vec<Line<'static>>) {
    let (View::Collection(kind) | View::Detail(kind)) = view;
    let is_detail = matches!(view, View::Detail(_));

    let mut left = vec![
        ui::section("Move"),
        binding("j k  ↓ ↑", "Down, up"),
        binding("gg  G", "Top, bottom"),
        binding("^D  ^U", "Page down, up"),
    ];
    if is_detail {
        left.push(binding("Esc", "Back to list"));
    } else {
        left.push(binding("↵", "Open"));
    }
    left.extend([
        Line::default(),
        ui::section("Go to"),
        binding("1", "Workflows"),
        binding("2", "Schedules"),
        binding("3", "Activities, if supported"),
        binding(":ns", "Switch namespace"),
        binding(":open <uri>", "Open a deep link"),
    ]);

    let spec = kind_spec(*kind);
    let mut right = vec![ui::section(spec.label)];
    for op in spec.operations {
        right.push(binding(op.key.to_string(), op.label));
    }
    match kind {
        KindId::WorkflowExecution => {
            right.push(binding(":signal <name>", "Signal workflow"));
            if is_detail {
                right.push(binding("a", "Pending activities"));
            }
        }
        KindId::Schedule => right.push(binding("w", "Workflows it started")),
        KindId::ActivityExecution => {}
    }
    if is_detail && detail_tabs_for_kind(*kind).is_some() {
        right.push(binding("h l  Tab", "Switch tab"));
    }
    if !is_detail {
        right.push(binding("/", "Filter"));
    }
    right.extend([
        Line::default(),
        ui::section("General"),
        binding(":", "Command palette"),
        binding("^R", "Refresh"),
        binding("q", "Quit"),
    ]);
    (left, right)
}

fn binding(key: impl Into<String>, desc: impl Into<String>) -> Line<'static> {
    Line::from(vec![
        ui::text(format!("{:<16}", key.into())),
        ui::dim(desc.into()),
    ])
}
