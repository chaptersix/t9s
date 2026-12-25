pub struct CommandDef {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub description: &'static str,
    /// Set when the command can't run without arguments.
    pub usage: Option<&'static str>,
}

pub static COMMANDS: &[CommandDef] = &[
    CommandDef {
        name: "workflows",
        aliases: &["wf"],
        description: "Workflows",
        usage: None,
    },
    CommandDef {
        name: "schedules",
        aliases: &["sch"],
        description: "Schedules",
        usage: None,
    },
    CommandDef {
        name: "activities",
        aliases: &["act"],
        description: "Activities",
        usage: None,
    },
    CommandDef {
        name: "namespace",
        aliases: &["ns"],
        description: "Switch namespace",
        usage: None,
    },
    CommandDef {
        name: "theme",
        aliases: &["th"],
        description: "Change theme",
        usage: None,
    },
    CommandDef {
        name: "signal",
        aliases: &["sig"],
        description: "Signal workflow…",
        usage: Some("signal <name> [json], e.g. :signal approve {\"ok\":true}"),
    },
    CommandDef {
        name: "open",
        aliases: &["goto"],
        description: "Open deep link…",
        usage: Some("open <uri>, e.g. :open temporal://tui/namespaces/default/workflows"),
    },
    CommandDef {
        name: "quit",
        aliases: &["q"],
        description: "Quit t9s",
        usage: None,
    },
    CommandDef {
        name: "help",
        aliases: &["h"],
        description: "Keyboard shortcuts",
        usage: None,
    },
];

pub fn matching_commands(input: &str) -> Vec<&'static CommandDef> {
    let input_lower = input.to_lowercase();
    COMMANDS
        .iter()
        .filter(|cmd| {
            cmd.name.starts_with(&input_lower)
                || cmd.aliases.iter().any(|a| a.starts_with(&input_lower))
        })
        .collect()
}

/// Commands the palette lists for `input`: none once arguments are being typed.
pub fn palette_matches(input: &str) -> Vec<&'static CommandDef> {
    if input.contains(' ') {
        vec![]
    } else {
        matching_commands(input)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_matching_commands() {
        assert_eq!(matching_commands("w").len(), 1);
        assert_eq!(matching_commands("w")[0].name, "workflows");

        assert_eq!(matching_commands("wf").len(), 1);
        assert_eq!(matching_commands("wf")[0].name, "workflows");

        assert_eq!(matching_commands("s").len(), 2); // schedules + signal
        assert_eq!(matching_commands("sch").len(), 1);
        assert_eq!(matching_commands("sch")[0].name, "schedules");

        assert_eq!(matching_commands("sig").len(), 1);
        assert_eq!(matching_commands("sig")[0].name, "signal");

        assert_eq!(matching_commands("act").len(), 1);
        assert_eq!(matching_commands("act")[0].name, "activities");

        assert_eq!(matching_commands("q").len(), 1);
        assert_eq!(matching_commands("q")[0].name, "quit");

        assert!(matching_commands("xyz").is_empty());
    }
}
