//! State behind the `:theme` picker. The highlighted theme is applied as you
//! move, so the app itself is the preview; `cancel` puts the old one back.

use super::{ghostty, Theme, TEMPORAL};

pub struct ThemeEntry {
    /// What `--theme` accepts: "auto", "temporal", or a Ghostty theme name or path.
    pub setting: String,
    pub theme: Theme,
}

impl ThemeEntry {
    pub fn label(&self) -> &str {
        match self.setting.as_str() {
            "auto" => "Match terminal",
            "temporal" => "Temporal",
            name => name,
        }
    }
}

pub struct ThemePicker {
    entries: Vec<ThemeEntry>,
    /// Indices into `entries` that match the filter.
    matches: Vec<usize>,
    /// Position in `matches`.
    selected: usize,
    /// The setting and theme in use when the picker opened.
    pub current: String,
    original: Theme,
}

impl ThemePicker {
    /// `terminal` is the theme built from the terminal's own palette, if it reported one.
    pub fn open(current: &str, terminal: Option<Theme>) -> Self {
        let mut entries = vec![
            ThemeEntry {
                setting: "auto".to_string(),
                theme: terminal.unwrap_or(TEMPORAL),
            },
            ThemeEntry {
                setting: "temporal".to_string(),
                theme: TEMPORAL,
            },
        ];
        entries.extend(
            ghostty::available()
                .into_iter()
                .map(|(setting, palette)| ThemeEntry {
                    setting,
                    theme: Theme::from_palette(&palette),
                }),
        );
        let original = super::current();
        // A theme loaded from a path isn't in any theme directory
        if !entries.iter().any(|entry| entry.setting == current) {
            entries.insert(
                2,
                ThemeEntry {
                    setting: current.to_string(),
                    theme: original,
                },
            );
        }
        let mut picker = Self {
            entries,
            matches: vec![],
            selected: 0,
            current: current.to_string(),
            original,
        };
        picker.filter("");
        picker
    }

    /// Keep themes whose label contains every word of `query`, and preview the first.
    /// Without a query, go back to the current theme.
    pub fn filter(&mut self, query: &str) {
        let words: Vec<String> = query.split_whitespace().map(str::to_lowercase).collect();
        self.matches = (0..self.entries.len())
            .filter(|&i| {
                let label = self.entries[i].label().to_lowercase();
                words.iter().all(|word| label.contains(word))
            })
            .collect();
        self.selected = if words.is_empty() {
            self.matches
                .iter()
                .position(|&i| self.entries[i].setting == self.current)
                .unwrap_or(0)
        } else {
            0
        };
        self.preview();
    }

    pub fn next(&mut self) {
        self.selected = (self.selected + 1).min(self.matches.len().saturating_sub(1));
        self.preview();
    }

    pub fn previous(&mut self) {
        self.selected = self.selected.saturating_sub(1);
        self.preview();
    }

    pub fn cancel(&self) {
        super::set(self.original);
    }

    pub fn selected(&self) -> Option<&ThemeEntry> {
        self.matches.get(self.selected).map(|&i| &self.entries[i])
    }

    pub fn selected_index(&self) -> usize {
        self.selected
    }

    pub fn matches(&self) -> impl ExactSizeIterator<Item = &ThemeEntry> {
        self.matches.iter().map(|&i| &self.entries[i])
    }

    /// Number of themes before filtering.
    pub fn total(&self) -> usize {
        self.entries.len()
    }

    fn preview(&self) {
        super::set(self.selected().map_or(self.original, |entry| entry.theme));
    }
}
