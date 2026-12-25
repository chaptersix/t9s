//! Shared building blocks, so every view uses the same spacing, type and motion.

use chrono::{DateTime, Local, Utc};
use ratatui::layout::{Alignment, Constraint, Layout, Margin, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{
    Block, BorderType, Borders, Clear, Padding, Paragraph, Scrollbar, ScrollbarOrientation,
    ScrollbarState,
};
use ratatui::Frame;

use crate::app::App;
use crate::domain::TaskQueueInfo;
use crate::theme;

const LABEL_WIDTH: usize = 20;
/// Below this, a value that doesn't fit beside its label moves under it.
const STACK_WIDTH: u16 = 48;

// ---------------------------------------------------------------- text styles

pub fn text(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(theme::current().text))
}

pub fn dim(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(theme::current().text_dim))
}

pub fn muted(s: impl Into<String>) -> Span<'static> {
    Span::styled(s.into(), Style::default().fg(theme::current().text_muted))
}

pub fn strong(s: impl Into<String>) -> Span<'static> {
    Span::styled(
        s.into(),
        Style::default()
            .fg(theme::current().text)
            .add_modifier(Modifier::BOLD),
    )
}

/// A coloured glyph with a neutral label: the colour marks state, the word stays legible.
pub fn status(symbol: &str, label: &str, color: Color) -> Vec<Span<'static>> {
    vec![
        Span::styled(format!("{symbol} "), Style::default().fg(color)),
        dim(label),
    ]
}

/// `label  [key]`, as used in modal footers.
pub fn key_hint(label: &str, key: &str) -> Vec<Span<'static>> {
    vec![
        muted(format!("{label} ")),
        Span::styled(
            format!(" {key} "),
            Style::default()
                .fg(theme::current().text_dim)
                .bg(theme::current().line),
        ),
    ]
}

/// Right-aligned hints for a modal's footer. The least important come first,
/// and are left out when the modal is narrow.
pub fn footer_hints(hints: &[(&str, &str)], width: u16) -> Line<'static> {
    let mut line = Line::default();
    for (label, key) in hints.iter().rev() {
        let mut spans = key_hint(label, key);
        if !line.spans.is_empty() {
            spans.push(Span::raw("   "));
        }
        spans.extend(line.spans.clone());
        let longer = Line::from(spans);
        if longer.width() > width as usize {
            break;
        }
        line = longer;
    }
    line.right_aligned()
}

// --------------------------------------------------------------------- layout

/// Whether the pane is too small to spend rows and columns on borders.
pub fn is_compact(frame: &Frame) -> bool {
    let area = frame.area();
    area.width < 50 || area.height < 10
}

/// A rounded block that sits on the chrome. Returns the padded area inside it.
/// In a small split it is a plain surface, which gives the borders' space to content.
pub fn panel(frame: &mut Frame, area: Rect) -> Rect {
    if is_compact(frame) {
        frame.render_widget(
            Block::default().style(Style::default().bg(theme::current().surface)),
            area,
        );
        return inset(area);
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(theme::current().surface))
        .border_style(
            Style::default()
                .fg(theme::current().line)
                .bg(theme::current().chrome),
        )
        .padding(Padding::horizontal(1));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

/// A panel with a title row. The blank row under the title goes first when space is short.
pub fn titled_panel(
    frame: &mut Frame,
    area: Rect,
    left: Line<'static>,
    right: Line<'static>,
) -> Rect {
    let inner = panel(frame, area);
    let gap = if inner.height >= 7 { 1 } else { 0 };
    let [title, _, body] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(gap),
        Constraint::Fill(1),
    ])
    .areas(inner);
    split_line(frame, title, left, right);
    body
}

/// Left text and right text on one row. The right side is dropped rather than overlapped.
pub fn split_line(frame: &mut Frame, area: Rect, left: Line<'static>, right: Line<'static>) {
    let right_width = right.width() as u16;
    let show_right = right_width > 0 && left.width() as u16 + right_width + 2 <= area.width;
    let left_width = if show_right {
        area.width - right_width
    } else {
        area.width
    };
    let left_area = Rect {
        width: left_width,
        ..area
    };
    frame.render_widget(truncate(left, left_width as usize), left_area);
    if show_right {
        let right_area = Rect {
            x: area.x + left_width,
            width: right_width,
            ..area
        };
        frame.render_widget(right, right_area);
    }
}

/// Dim everything drawn so far and open a raised surface on top of it.
pub fn modal(frame: &mut Frame, area: Rect, width: u16, height: u16) -> Rect {
    for cell in &mut frame.buffer_mut().content {
        cell.fg = theme::blend(cell.fg, theme::current().scrim, 0.55);
        cell.bg = theme::blend(cell.bg, theme::current().scrim, 0.55);
    }

    let (margin_x, margin_y) = if is_compact(frame) { (0, 0) } else { (4, 2) };
    let width = width.min(area.width.saturating_sub(margin_x));
    let height = height.min(area.height.saturating_sub(margin_y));
    let modal_area = Rect {
        x: area.x + (area.width - width) / 2,
        // Slightly above centre, where the eye already is
        y: area.y + (area.height - height) / 3,
        width,
        height,
    };
    surface(frame, modal_area)
}

/// A raised, rounded box over whatever is already drawn.
pub fn surface(frame: &mut Frame, area: Rect) -> Rect {
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .style(Style::default().bg(theme::current().raised))
        .border_style(Style::default().fg(theme::current().edge));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    inner
}

/// Rows of a palette: input, rule, list, rule, footer.
pub fn palette_rows(inner: Rect) -> [Rect; 5] {
    let [input, top, list, bottom, footer] = Layout::vertical([
        Constraint::Length(1),
        Constraint::Length(1),
        Constraint::Fill(1),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .areas(inner);
    [inset(input), top, list, bottom, inset(footer)]
}

pub fn inset(area: Rect) -> Rect {
    area.inner(Margin::new(1, 0))
}

/// Text input with a block cursor, or a placeholder while empty.
pub fn input_line(prompt: &str, value: &str, placeholder: &str, width: u16) -> Line<'static> {
    let cursor = Style::default()
        .fg(theme::current().raised)
        .bg(theme::current().text);
    let mut spans = vec![Span::styled(
        format!("{prompt} "),
        Style::default().fg(theme::current().accent_text),
    )];
    if value.is_empty() {
        let mut chars = placeholder.chars();
        let first = chars.next().unwrap_or(' ');
        spans.push(Span::styled(first.to_string(), cursor));
        spans.push(muted(chars.as_str()));
    } else {
        // Keep the end of long input in view: that is where the typing happens
        let room = (width as usize).saturating_sub(prompt.chars().count() + 2);
        let mut start = value.len();
        let mut used = 0;
        for (i, c) in value.char_indices().rev() {
            used += char_width(c);
            if used > room {
                break;
            }
            start = i;
        }
        spans.push(text(&value[start..]));
        spans.push(Span::styled(" ", cursor));
    }
    Line::from(spans)
}

pub fn rule(frame: &mut Frame, area: Rect) {
    frame.render_widget(
        Span::styled(
            "─".repeat(area.width as usize),
            Style::default().fg(theme::current().line),
        ),
        area,
    );
}

/// A quiet, centred message for loading and empty states.
pub fn placeholder(frame: &mut Frame, area: Rect, title: &str, hint: &str) {
    let mut lines = vec![Line::from(dim(title))];
    if !hint.is_empty() {
        lines.push(Line::from(muted(hint)));
    }
    let height = lines.len() as u16;
    let y = area.y + area.height.saturating_sub(height) * 2 / 5;
    let target = Rect {
        y,
        height: height.min(area.height),
        ..area
    };
    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center), target);
}

/// Scroll position drawn over a panel's right border; absent when everything fits.
/// `area` is the panel's padded inner area.
pub fn scrollbar(frame: &mut Frame, area: Rect, total: usize, offset: usize) {
    let visible = area.height as usize;
    if total <= visible || area.is_empty() {
        return;
    }
    let track = Rect {
        width: area.width + 2, // right padding + border
        ..area
    }
    .intersection(frame.area());
    let mut state = ScrollbarState::new(total - visible + 1)
        .viewport_content_length(visible)
        .position(offset);
    frame.render_stateful_widget(
        Scrollbar::new(ScrollbarOrientation::VerticalRight)
            .begin_symbol(None)
            .end_symbol(None)
            .track_symbol(None)
            .thumb_symbol("┃")
            .thumb_style(
                Style::default()
                    .fg(theme::current().text_muted)
                    .bg(theme::current().chrome),
            ),
        track,
        &mut state,
    );
}

/// Draw a detail view's scrollable body, and record how far it can scroll so
/// that `G` and page-down stop at the last line instead of running past it.
pub fn scroll_body(app: &App, frame: &mut Frame, area: Rect, lines: Vec<Line<'static>>) {
    let total = lines.len();
    let max = total
        .saturating_sub(area.height as usize)
        .min(u16::MAX as usize) as u16;
    app.detail_max_scroll.set(max);
    app.viewport_height.set(area.height);
    let offset = app.detail_scroll.min(max);
    frame.render_widget(Paragraph::new(lines).scroll((offset, 0)), area);
    scrollbar(frame, area, total, offset as usize);
}

// -------------------------------------------------------------------- content

/// Tab titles as a panel heading. Collapses to the active tab when they don't fit.
pub fn tabs(labels: &[&str], active: usize, width: u16) -> Line<'static> {
    let mut spans = Vec::new();
    for (i, label) in labels.iter().enumerate() {
        if i > 0 {
            spans.push(Span::raw("   "));
        }
        spans.push(if i == active {
            strong(*label).underlined_accent()
        } else {
            muted(*label)
        });
    }
    let line = Line::from(spans);
    if line.width() <= width as usize {
        return line;
    }
    Line::from(vec![
        muted("‹ "),
        strong(labels.get(active).copied().unwrap_or("")),
        muted(format!(" ›  {}/{}", active + 1, labels.len())),
    ])
}

trait UnderlinedAccent {
    fn underlined_accent(self) -> Self;
}

impl UnderlinedAccent for Span<'static> {
    fn underlined_accent(self) -> Self {
        let style = self.style.fg(theme::current().accent_text);
        self.style(style.add_modifier(Modifier::UNDERLINED))
    }
}

pub fn section(title: &str) -> Line<'static> {
    Line::from(strong(title))
}

/// `Label      value`, wrapping long values under themselves.
pub fn field(label: &str, value: &str, width: u16) -> Vec<Line<'static>> {
    if value.is_empty() {
        return field_spans(label, vec![muted("–")], width);
    }
    let room = (width as usize).saturating_sub(LABEL_WIDTH);
    if width < STACK_WIDTH && Span::raw(value).width() > room {
        let mut lines = vec![Line::from(muted(label))];
        lines.extend(
            wrap(value, width as usize)
                .into_iter()
                .map(|chunk| Line::from(text(chunk))),
        );
        return lines;
    }
    wrap(value, room)
        .into_iter()
        .enumerate()
        .map(|(i, chunk)| {
            let label = if i == 0 { label } else { "" };
            Line::from(vec![muted(format!("{label:<LABEL_WIDTH$}")), text(chunk)])
        })
        .collect()
}

/// A field whose value is already styled.
pub fn field_spans(label: &str, value: Vec<Span<'static>>, width: u16) -> Vec<Line<'static>> {
    let value_width: usize = value.iter().map(Span::width).sum();
    if width < STACK_WIDTH && LABEL_WIDTH + value_width > width as usize {
        return vec![
            Line::from(muted(label)),
            truncate(Line::from(value), width as usize),
        ];
    }
    let mut spans = vec![muted(format!("{label:<LABEL_WIDTH$}"))];
    spans.extend(value);
    vec![Line::from(spans)]
}

/// Pretty-printed JSON with recessed keys, wrapped to `width`.
pub fn json(value: Option<&serde_json::Value>, width: u16) -> Vec<Line<'static>> {
    let Some(value) = value else {
        return vec![Line::from(muted("None"))];
    };
    let pretty = serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string());
    pretty
        .lines()
        .flat_map(|line| {
            let mut chunks = wrap(line, width as usize).into_iter();
            let first = json_line(&chunks.next().unwrap_or_default());
            std::iter::once(first).chain(chunks.map(|c| Line::from(text(c))))
        })
        .collect()
}

fn json_line(line: &str) -> Line<'static> {
    let body = line.trim_start();
    let indent = &line[..line.len() - body.len()];
    let (key, value) = match body.find("\": ") {
        Some(end) if body.starts_with('"') => body.split_at(end + 3),
        _ => ("", body),
    };
    let (value, comma) = match value.strip_suffix(',') {
        Some(value) => (value, ","),
        None => (value, ""),
    };
    let value_style = match value.chars().next() {
        Some('"') => Style::default().fg(theme::current().text),
        Some(c) if c.is_ascii_alphanumeric() || c == '-' => {
            Style::default().fg(theme::current().accent_text)
        }
        _ => Style::default().fg(theme::current().text_muted),
    };
    Line::from(vec![
        Span::raw(indent.to_string()),
        muted(key),
        Span::styled(value.to_string(), value_style),
        muted(comma),
    ])
}

pub fn task_queue(tq: &TaskQueueInfo, width: u16) -> Vec<Line<'static>> {
    let mut lines = field("Task queue", &tq.name, width);
    lines.extend(field("Pollers", &tq.pollers.len().to_string(), width));
    lines.push(Line::default());

    if tq.pollers.is_empty() {
        lines.push(Line::from(status(
            "○",
            "No workers are polling this task queue",
            theme::current().yellow,
        )));
        return lines;
    }

    let identity_width = (width as usize).saturating_sub(28).clamp(12, 48);
    lines.push(Line::from(muted(format!(
        "{:<identity_width$}  {:<12}  {}",
        "Identity", "Last seen", "Rate"
    ))));
    for p in &tq.pollers {
        let seen = p.last_access_time.map(relative).unwrap_or("–".into());
        lines.push(Line::from(vec![
            text(fit(&p.identity, identity_width)),
            dim(format!("  {seen:<12}  ")),
            muted(format!("{:.1}/s", p.rate_per_second)),
        ]));
    }
    lines
}

// ----------------------------------------------------------------------- time

pub fn timestamp(dt: DateTime<Utc>) -> String {
    dt.with_timezone(&Local)
        .format("%Y-%m-%d %H:%M:%S")
        .to_string()
}

/// Exact time first, distance second.
pub fn timestamp_field(label: &str, dt: Option<DateTime<Utc>>, width: u16) -> Vec<Line<'static>> {
    field_spans(
        label,
        match dt {
            Some(dt) => vec![text(timestamp(dt)), muted(format!("  {}", relative(dt)))],
            None => vec![muted("–")],
        },
        width,
    )
}

/// `just now`, `4m ago`, `in 3h`.
pub fn relative(dt: DateTime<Utc>) -> String {
    let secs = (Utc::now() - dt).num_seconds();
    match secs {
        -1..=1 => "just now".to_string(),
        s if s < 0 => format!("in {}", coarse(-s)),
        s => format!("{} ago", coarse(s)),
    }
}

fn coarse(secs: i64) -> String {
    match secs {
        0..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m", secs / 60),
        3600..=86_399 => format!("{}h", secs / 3600),
        _ => format!("{}d", secs / 86_400),
    }
}

/// Elapsed time to two units: `240ms`, `4.2s`, `3m 12s`, `2d 4h`.
pub fn duration(d: chrono::Duration) -> String {
    let ms = d.num_milliseconds().max(0);
    let secs = ms / 1000;
    match secs {
        0 => format!("{ms}ms"),
        1..=9 => format!("{:.1}s", (ms / 100) as f64 / 10.0),
        10..=59 => format!("{secs}s"),
        60..=3599 => format!("{}m {}s", secs / 60, secs % 60),
        3600..=86_399 => format!("{}h {}m", secs / 3600, secs % 3600 / 60),
        _ => format!("{}d {}h", secs / 86_400, secs % 86_400 / 3600),
    }
}

// ------------------------------------------------------------------ measuring

fn char_width(c: char) -> usize {
    let mut buf = [0u8; 4];
    Span::raw(&*c.encode_utf8(&mut buf)).width()
}

/// Break at the column, not at words: IDs, JSON and stack traces have to stay copyable.
pub fn wrap(s: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut out = Vec::new();
    for line in s.split('\n') {
        // Tabs and other control characters have no width and would corrupt the row
        let line = line.replace('\t', "    ");
        let mut current = String::new();
        let mut used = 0;
        for c in line.chars().filter(|c| !c.is_control()) {
            let w = char_width(c);
            if used + w > width && !current.is_empty() {
                out.push(std::mem::take(&mut current));
                used = 0;
            }
            current.push(c);
            used += w;
        }
        out.push(current);
    }
    out
}

/// Truncate with an ellipsis, then pad to exactly `width` columns.
pub fn fit(s: &str, width: usize) -> String {
    let line = truncate(Line::raw(s.to_string()), width);
    let pad = width.saturating_sub(line.width());
    let mut out: String = line.spans.iter().map(|s| s.content.as_ref()).collect();
    out.push_str(&" ".repeat(pad));
    out
}

pub fn truncate(line: Line<'static>, width: usize) -> Line<'static> {
    if line.width() <= width {
        return line;
    }
    let mut room = width.saturating_sub(1);
    let mut spans: Vec<Span<'static>> = Vec::new();
    for span in line.spans {
        let mut kept = String::new();
        let mut cut = false;
        for c in span.content.chars() {
            let w = char_width(c);
            if w > room {
                cut = true;
                break;
            }
            room -= w;
            kept.push(c);
        }
        if cut && width > 0 {
            kept.push('…');
        }
        spans.push(Span::styled(kept, span.style));
        if cut {
            break;
        }
    }
    Line::from(spans)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncate_marks_the_cut_and_respects_width() {
        let line = Line::from(vec![text("order-"), dim("shipment")]);
        assert_eq!(truncate(line.clone(), 14), line);
        let cut = truncate(line, 8);
        assert_eq!(cut.width(), 8);
        assert_eq!(cut.to_string(), "order-s…");
        assert_eq!(fit("ab", 4), "ab  ");
    }

    #[test]
    fn wrap_keeps_every_character() {
        assert_eq!(wrap("abcdef", 4), vec!["abcd", "ef"]);
        assert_eq!(wrap("a\n\nb", 4), vec!["a", "", "b"]);
        // Double-width characters never straddle the edge
        assert_eq!(wrap("日本語", 5), vec!["日本", "語"]);
        assert_eq!(wrap("日本", 1), vec!["日", "本"]);
    }

    #[test]
    fn durations_use_at_most_two_units() {
        let ms = chrono::Duration::milliseconds;
        assert_eq!(duration(ms(240)), "240ms");
        assert_eq!(duration(ms(4_250)), "4.2s");
        assert_eq!(duration(ms(192_000)), "3m 12s");
        assert_eq!(duration(ms(187_200_000)), "2d 4h");
    }
}
