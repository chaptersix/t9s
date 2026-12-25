use ratatui::layout::Rect;
use ratatui::text::{Line, Span};
use ratatui::Frame;

use crate::app::{App, InputMode, View};
use crate::kinds::{detail_tabs_for_kind, kind_spec, KindId};
use crate::widgets::ui;

pub fn render(app: &App, frame: &mut Frame, area: Rect) {
    let hints = match app.input_mode {
        // Modals carry their own hints
        InputMode::Command | InputMode::Search => return,
        InputMode::PendingG => vec![hint("g", "top"), hint("Esc", "cancel")],
        InputMode::Normal => view_hints(&app.view),
    };

    // Help stays pinned to the right, so every other key is still one step away
    // when a narrow terminal drops hints from the end.
    let help = Line::from(render_hint(&hint("?", "help")));
    let room = (area.width as usize).saturating_sub(help.width() + 3);

    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut used = 0;
    for h in &hints {
        let gap = if spans.is_empty() { 0 } else { 3 };
        let parts = render_hint(h);
        let width: usize = parts.iter().map(Span::width).sum();
        if used + gap + width > room {
            break;
        }
        spans.push(Span::raw(" ".repeat(gap)));
        spans.extend(parts);
        used += gap + width;
    }
    ui::split_line(frame, area, Line::from(spans), help);
}

fn hint(key: &str, desc: &str) -> (String, String) {
    (key.to_string(), desc.to_string())
}

fn render_hint((key, desc): &(String, String)) -> Vec<Span<'static>> {
    vec![ui::dim(key.clone()), ui::muted(format!(" {desc}"))]
}

fn view_hints(view: &View) -> Vec<(String, String)> {
    let kind = match view {
        View::Collection(kind) | View::Detail(kind) => *kind,
    };
    let mut hints = match view {
        View::Collection(_) => vec![
            hint("↵", "open"),
            hint("/", "filter"),
            hint(":", "commands"),
        ],
        View::Detail(_) => {
            let mut hints = vec![hint("Esc", "back")];
            if detail_tabs_for_kind(kind).is_some() {
                hints.push(hint("h/l", "tabs"));
            }
            hints.push(hint("j/k", "scroll"));
            hints
        }
    };
    hints.extend(kind_spec(kind).operations.iter().map(|op| {
        // "Cancel workflow" -> "cancel": the view already says what it applies to
        let verb = op.label.split_whitespace().next().unwrap_or(op.label);
        hint(&op.key.to_string(), &verb.to_lowercase())
    }));
    if kind == KindId::Schedule {
        hints.push(hint("w", "workflows"));
    }
    if matches!(view, View::Collection(_)) {
        hints.push(hint("q", "quit"));
    }
    hints
}
