//! Colours.
//!
//! By default t9s wears the terminal's own theme: it asks the terminal for its
//! palette and derives every shade it needs from that. A Ghostty theme can be
//! named instead, and Temporal's brand colours are the fallback.
//!
//! Whatever the source, hue is reserved for selection and status, and statuses
//! follow the Temporal Web UI: blue is in flight, green is done.

pub mod ghostty;
pub mod picker;
pub mod terminal;

use std::cell::Cell;
use std::path::PathBuf;

use ratatui::style::Color;

/// What a terminal theme provides. ANSI colours may be missing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Palette {
    pub background: Color,
    pub foreground: Color,
    pub ansi: [Option<Color>; 16],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    // Surfaces, from the window frame inwards
    pub chrome: Color,
    pub surface: Color,
    pub raised: Color,
    pub line: Color,
    /// Border of a raised surface
    pub edge: Color,
    /// What everything behind a modal fades towards
    pub scrim: Color,

    pub accent: Color,
    /// The accent, adjusted until legible as text
    pub accent_text: Color,
    pub selection: Color,

    pub text: Color,
    pub text_dim: Color,
    pub text_muted: Color,

    pub green: Color,
    pub blue: Color,
    pub red: Color,
    pub yellow: Color,
    pub orange: Color,
    pub violet: Color,
}

pub const TEMPORAL: Theme = Theme {
    chrome: Color::Rgb(28, 28, 31),
    surface: Color::Rgb(20, 20, 20), // Space Black #141414
    raised: Color::Rgb(44, 44, 49),
    line: Color::Rgb(54, 54, 60),
    edge: Color::Rgb(78, 78, 86),
    scrim: Color::Rgb(12, 12, 13),

    accent: Color::Rgb(68, 76, 231), // UV #444CE7
    accent_text: Color::Rgb(151, 157, 255),
    selection: Color::Rgb(36, 38, 74),

    text: Color::Rgb(248, 250, 252), // Off White #F8FAFC
    text_dim: Color::Rgb(172, 176, 186),
    text_muted: Color::Rgb(124, 128, 140),

    green: Color::Rgb(74, 210, 149),
    blue: Color::Rgb(96, 165, 250),
    red: Color::Rgb(248, 113, 113),
    yellow: Color::Rgb(245, 196, 81),
    orange: Color::Rgb(251, 146, 60),
    violet: Color::Rgb(192, 132, 252),
};

thread_local! {
    // Drawing happens on one thread, the one that calls `set`
    static CURRENT: Cell<Theme> = const { Cell::new(TEMPORAL) };
}

pub fn current() -> Theme {
    CURRENT.get()
}

pub fn set(theme: Theme) {
    CURRENT.set(theme);
}

/// Turn a theme setting into colours: "auto", "temporal", or a Ghostty theme name or path.
/// `terminal` is what "auto" stands for, when the terminal reported its palette.
pub fn resolve(setting: &str, terminal: Option<Theme>) -> Result<Theme, String> {
    match setting {
        "auto" => Ok(terminal.unwrap_or(TEMPORAL)),
        "temporal" => Ok(TEMPORAL),
        name => ghostty::load(name).map(|palette| Theme::from_palette(&palette)),
    }
}

/// The theme chosen with `:theme`, kept in its own file so config.toml stays hand-written.
fn saved_path() -> Option<PathBuf> {
    Some(dirs::config_dir()?.join("t9s").join("theme"))
}

pub fn load_saved() -> Option<String> {
    let setting = std::fs::read_to_string(saved_path()?).ok()?;
    let setting = setting.trim();
    (!setting.is_empty()).then(|| setting.to_string())
}

pub fn save(setting: &str) -> std::io::Result<()> {
    let path = saved_path().ok_or(std::io::ErrorKind::NotFound)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, format!("{setting}\n"))
}

impl Theme {
    pub fn from_palette(palette: &Palette) -> Self {
        let surface = palette.background;
        let text = palette.foreground;
        let step = |amount| blend(surface, text, amount);
        // Raised surfaces are the closest to the text colour, so they set the bar for contrast
        let raised = step(0.10);
        let ansi = |index: usize, fallback| palette.ansi[index].unwrap_or(fallback);
        let status = |color| legible(color, raised, text, 3.0);

        let accent = ansi(4, TEMPORAL.accent);
        let red = ansi(1, TEMPORAL.red);
        let yellow = ansi(3, TEMPORAL.yellow);
        Self {
            chrome: step(0.04),
            surface,
            raised,
            line: step(0.17),
            edge: step(0.28),
            scrim: blend(surface, Color::Rgb(0, 0, 0), 0.4),

            accent,
            accent_text: legible(accent, raised, text, 4.5),
            selection: blend(surface, accent, 0.22),

            text,
            text_dim: legible(step(0.75), raised, text, 4.5),
            text_muted: legible(step(0.55), raised, text, 3.2),

            green: status(ansi(2, TEMPORAL.green)),
            blue: status(ansi(4, TEMPORAL.blue)),
            red: status(red),
            yellow: status(yellow),
            // The 16 colours have no orange
            orange: status(blend(red, yellow, 0.5)),
            violet: status(ansi(5, TEMPORAL.violet)),
        }
    }

    /// The colour for text placed on a solid fill.
    pub fn on(&self, fill: Color) -> Color {
        [
            self.text,
            self.surface,
            Color::Rgb(255, 255, 255),
            Color::Rgb(0, 0, 0),
        ]
        .into_iter()
        .reduce(|best, next| {
            // Prefer the theme's own colours; leave them only when they can't be read
            if contrast(best, fill) >= 4.5 || contrast(next, fill) <= contrast(best, fill) {
                best
            } else {
                next
            }
        })
        .unwrap_or(self.text)
    }
}

/// Mix `from` towards `to`; `amount` runs from 0.0 (unchanged) to 1.0.
/// Colours that aren't RGB have no known value, so they are returned as is.
pub fn blend(from: Color, to: Color, amount: f32) -> Color {
    match (from, to) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * amount).round() as u8;
            Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
        }
        _ => from,
    }
}

/// Move `color` towards `text` only as far as it takes to reach `min` contrast.
fn legible(color: Color, background: Color, text: Color, min: f32) -> Color {
    (0..=10)
        .map(|i| blend(color, text, i as f32 / 10.0))
        .find(|c| contrast(*c, background) >= min)
        .unwrap_or(text)
}

/// WCAG contrast ratio, from 1 to 21.
fn contrast(a: Color, b: Color) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

fn luminance(color: Color) -> f32 {
    let Color::Rgb(r, g, b) = color else {
        return 0.0;
    };
    let linear = |c: u8| {
        let c = c as f32 / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn palette(source: &str) -> Palette {
        ghostty::parse(source).unwrap()
    }

    const MOCHA: &str = "palette = 1=#f38ba8\npalette = 2=#a6e3a1\npalette = 4=#89b4fa\n\
                         background = #1e1e2e\nforeground = #cdd6f4";
    const SOLARIZED_LIGHT: &str = "palette = 1=#dc322f\npalette = 2=#859900\n\
                                   palette = 3=#b58900\npalette = 4=#268bd2\n\
                                   background = #fdf6e3\nforeground = #657b83";

    #[test]
    fn uses_the_themes_own_colours() {
        let theme = Theme::from_palette(&palette(MOCHA));
        assert_eq!(theme.surface, Color::Rgb(0x1e, 0x1e, 0x2e));
        assert_eq!(theme.text, Color::Rgb(0xcd, 0xd6, 0xf4));
        assert_eq!(theme.accent, Color::Rgb(0x89, 0xb4, 0xfa));
        assert_eq!(theme.green, Color::Rgb(0xa6, 0xe3, 0xa1));
    }

    #[test]
    fn derived_colours_stay_legible_on_light_and_dark() {
        for source in [MOCHA, SOLARIZED_LIGHT] {
            let t = Theme::from_palette(&palette(source));
            // A theme's own text is the ceiling: nothing derived can beat it
            let ceiling = contrast(t.text, t.raised);
            for c in [t.green, t.blue, t.red, t.yellow, t.orange, t.violet] {
                assert!(contrast(c, t.raised) >= 3.0_f32.min(ceiling));
            }
            assert!(contrast(t.text_muted, t.raised) >= 3.2_f32.min(ceiling));
            assert!(contrast(t.on(t.accent), t.accent) >= 4.5);
            assert!(contrast(t.on(t.red), t.red) >= 4.5);
        }
    }
}
