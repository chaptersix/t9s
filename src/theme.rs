//! Colour tokens.
//!
//! The palette is neutral on purpose: Temporal's Space Black for content, a
//! slightly lifted grey for the chrome around it, and UV for selection only.
//! Every other hue means a status, matching the Temporal Web UI.

use ratatui::style::Color;

// Surfaces, from the window frame inwards
pub const CHROME: Color = Color::Rgb(28, 28, 31);
pub const SURFACE: Color = Color::Rgb(20, 20, 20); // Space Black #141414
pub const RAISED: Color = Color::Rgb(44, 44, 49);
pub const LINE: Color = Color::Rgb(54, 54, 60);
pub const EDGE: Color = Color::Rgb(78, 78, 86); // Border of a raised surface
pub const SCRIM: Color = Color::Rgb(12, 12, 13);

// Accent
pub const UV: Color = Color::Rgb(68, 76, 231); // #444CE7
pub const UV_TEXT: Color = Color::Rgb(151, 157, 255); // UV lifted until legible as text
pub const SELECTION: Color = Color::Rgb(36, 38, 74); // UV laid over SURFACE

// Text
pub const TEXT: Color = Color::Rgb(248, 250, 252); // Off White #F8FAFC
pub const TEXT_DIM: Color = Color::Rgb(172, 176, 186);
pub const TEXT_MUTED: Color = Color::Rgb(124, 128, 140);

// Status
pub const GREEN: Color = Color::Rgb(74, 210, 149);
pub const BLUE: Color = Color::Rgb(96, 165, 250);
pub const RED: Color = Color::Rgb(248, 113, 113);
pub const YELLOW: Color = Color::Rgb(245, 196, 81);
pub const ORANGE: Color = Color::Rgb(251, 146, 60);
pub const VIOLET: Color = Color::Rgb(192, 132, 252);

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
