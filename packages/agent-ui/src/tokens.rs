//! The Ingenious design tokens (#606): the Clan colours for the light and
//! dark themes (docs/design), and the shadcn names the components use,
//! mapped onto them. apps/ui's stylesheet defines the same variables, and a
//! test keeps the two in step. An app without that stylesheet can put
//! [`css`] in a `<style>` element to theme these components.

/// One design token: a CSS custom property and its value in each theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    /// The property's name without the leading `--`.
    pub name: &'static str,
    pub light: &'static str,
    pub dark: &'static str,
}

/// Light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    Light,
    Dark,
}

impl Token {
    /// This token's value in `theme`.
    pub fn value(&self, theme: Theme) -> &'static str {
        match theme {
            Theme::Light => self.light,
            Theme::Dark => self.dark,
        }
    }
}

/// The Clan tokens.
pub const TOKENS: &[Token] = &[
    Token {
        name: "ground",
        light: "#eceeea",
        dark: "#0f1311",
    },
    Token {
        name: "surface",
        light: "#f8f9f6",
        dark: "#161b18",
    },
    Token {
        name: "surface-raised",
        light: "#ffffff",
        dark: "#1e2521",
    },
    Token {
        name: "surface-sunken",
        light: "#e1e4de",
        dark: "#0a0d0c",
    },
    Token {
        name: "line",
        light: "#cdd2ca",
        dark: "#2c3530",
    },
    Token {
        name: "line-strong",
        light: "#78827a",
        dark: "#6b7870",
    },
    Token {
        name: "ink",
        light: "#141a17",
        dark: "#eaeee9",
    },
    Token {
        name: "ink-muted",
        light: "#4b5550",
        dark: "#a6b0a9",
    },
    Token {
        name: "on-ink",
        light: "#f8f9f6",
        dark: "#0f1311",
    },
    Token {
        name: "focus",
        light: "#141a17",
        dark: "#eaeee9",
    },
    Token {
        name: "proof",
        light: "#0b6673",
        dark: "#56cfd6",
    },
    Token {
        name: "on-proof",
        light: "#ffffff",
        dark: "#06262b",
    },
    Token {
        name: "proof-wash",
        light: "#d6ebee",
        dark: "#10323a",
    },
    Token {
        name: "gate",
        light: "#e5ad1c",
        dark: "#f0bf3f",
    },
    Token {
        name: "on-gate",
        light: "#241a00",
        dark: "#241a00",
    },
    Token {
        name: "gate-ink",
        light: "#755200",
        dark: "#f0bf3f",
    },
    Token {
        name: "gate-wash",
        light: "#f8ecc9",
        dark: "#33290f",
    },
    Token {
        name: "halt",
        light: "#b5360e",
        dark: "#ff8f5e",
    },
    Token {
        name: "on-halt",
        light: "#ffffff",
        dark: "#2b0e02",
    },
    Token {
        name: "halt-wash",
        light: "#f9e0d6",
        dark: "#3a1c10",
    },
    Token {
        name: "up",
        light: "#1d58b3",
        dark: "#86b4ff",
    },
    Token {
        name: "down",
        light: "#9a4a06",
        dark: "#f2a96f",
    },
    Token {
        name: "added",
        light: "#1d58b3",
        dark: "#86b4ff",
    },
    Token {
        name: "added-wash",
        light: "#dde8f8",
        dark: "#16294a",
    },
    Token {
        name: "removed",
        light: "#9a4a06",
        dark: "#f2a96f",
    },
    Token {
        name: "removed-wash",
        light: "#f7e5d2",
        dark: "#3a2511",
    },
    Token {
        name: "iron",
        light: "#1b2420",
        dark: "#0a0d0c",
    },
    Token {
        name: "iron-raised",
        light: "#2f3b35",
        dark: "#222b26",
    },
    Token {
        name: "on-iron",
        light: "#eaeee9",
        dark: "#eaeee9",
    },
    Token {
        name: "on-iron-muted",
        light: "#a6b0a9",
        dark: "#a6b0a9",
    },
    Token {
        name: "shadow-raised",
        light: "0 8px 24px rgba(20, 26, 23, 0.18)",
        dark: "0 8px 24px rgba(0, 0, 0, 0.55)",
    },
];

/// The names the components' classes use (`bg-card`, `text-destructive`),
/// each with the Clan token it stands for in both themes.
pub const ALIASES: &[(&str, &str)] = &[
    ("background", "ground"),
    ("foreground", "ink"),
    ("card", "surface"),
    ("card-foreground", "ink"),
    ("popover", "surface-raised"),
    ("popover-foreground", "ink"),
    ("primary", "ink"),
    ("primary-foreground", "on-ink"),
    ("secondary", "surface-sunken"),
    ("secondary-foreground", "ink"),
    ("accent", "surface-sunken"),
    ("accent-foreground", "ink"),
    ("destructive", "halt"),
    ("destructive-foreground", "on-halt"),
    ("muted", "surface-sunken"),
    ("muted-foreground", "ink-muted"),
    ("border", "line"),
    ("input", "line-strong"),
    ("ring", "focus"),
    ("sidebar", "surface"),
    ("sidebar-foreground", "ink"),
    ("sidebar-primary", "ink"),
    ("sidebar-primary-foreground", "on-ink"),
    ("sidebar-accent", "surface-sunken"),
    ("sidebar-accent-foreground", "ink"),
    ("sidebar-border", "line"),
    ("sidebar-ring", "focus"),
    ("chart-1", "ink"),
    ("chart-2", "up"),
    ("chart-3", "down"),
    ("chart-4", "ink-muted"),
    ("chart-5", "line-strong"),
    ("success", "proof"),
    ("success-foreground", "on-proof"),
    ("success-light", "proof-wash"),
    ("success-dark", "proof"),
    ("warning", "gate"),
    ("warning-foreground", "on-gate"),
    ("warning-light", "gate-wash"),
    ("warning-dark", "gate-ink"),
    ("info", "up"),
    ("info-foreground", "on-proof"),
    ("info-light", "added-wash"),
    ("info-dark", "up"),
    ("shadow-md", "shadow-raised"),
    ("shadow-lg", "shadow-raised"),
    ("shadow-xl", "shadow-raised"),
    ("shadow-2xl", "shadow-raised"),
];

/// A token by name, Clan or alias.
pub fn token(name: &str) -> Option<&'static Token> {
    let name = ALIASES
        .iter()
        .find(|(alias, _)| *alias == name)
        .map_or(name, |(_, target)| target);
    TOKENS.iter().find(|token| token.name == name)
}

/// The tokens as CSS: the light values on `:root`, the dark ones under
/// `.dark` or `[data-theme="dark"]`, and the aliases on both.
pub fn css() -> String {
    let block = |selector: &str, theme: Theme| {
        let mut out = format!("{selector} {{\n");
        for token in TOKENS {
            out.push_str(&format!("  --{}: {};\n", token.name, token.value(theme)));
        }
        out.push_str("}\n");
        out
    };
    let mut out = block(":root,\n[data-theme=\"light\"]", Theme::Light);
    out.push_str(&block(".dark,\n[data-theme=\"dark\"]", Theme::Dark));
    out.push_str(":root,\n.dark,\n[data-theme=\"dark\"] {\n");
    for (alias, target) in ALIASES {
        out.push_str(&format!("  --{alias}: var(--{target});\n"));
    }
    out.push_str("}\n");
    out
}

/// The WCAG 2 contrast ratio of two `#rrggbb` colours, from 1 to 21; `None`
/// for anything else.
pub fn contrast(a: &str, b: &str) -> Option<f64> {
    let (a, b) = (luminance(a)?, luminance(b)?);
    let (light, dark) = if a > b { (a, b) } else { (b, a) };
    Some((light + 0.05) / (dark + 0.05))
}

fn luminance(hex: &str) -> Option<f64> {
    let hex = hex.strip_prefix('#').filter(|h| h.len() == 6)?;
    let channel = |i: usize| -> Option<f64> {
        let c = f64::from(u8::from_str_radix(&hex[i..i + 2], 16).ok()?) / 255.0;
        Some(if c <= 0.039_28 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        })
    };
    Some(0.2126 * channel(0)? + 0.7152 * channel(2)? + 0.0722 * channel(4)?)
}
