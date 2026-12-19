//! The SideRail's sections and the settings pages, as data: which route
//! each opens, its label key and its icon, and which section a path
//! belongs to.

use components::icon::IconType;

use crate::app::Route;

/// A SideRail section, in rail order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Chat,
    Work,
    Bots,
    Scheduled,
    Artifacts,
    Reviewer,
    Security,
    Usage,
    Settings,
}

impl Section {
    /// Every section, top to bottom.
    pub const ALL: [Section; 9] = [
        Section::Chat,
        Section::Work,
        Section::Bots,
        Section::Scheduled,
        Section::Artifacts,
        Section::Reviewer,
        Section::Security,
        Section::Usage,
        Section::Settings,
    ];

    /// The catalogue key of the section's name.
    pub fn label(self) -> &'static str {
        match self {
            Section::Chat => "layout.section.chat",
            Section::Work => "layout.section.work",
            Section::Bots => "layout.section.bots",
            Section::Scheduled => "layout.section.scheduled",
            Section::Artifacts => "layout.section.artifacts",
            Section::Reviewer => "layout.section.reviewer",
            Section::Security => "layout.section.security",
            Section::Usage => "layout.section.usage",
            Section::Settings => "layout.section.settings",
        }
    }

    /// The section's icon.
    pub fn icon(self) -> IconType {
        match self {
            Section::Chat => IconType::MessageSquare,
            Section::Work => IconType::Layers,
            Section::Bots => IconType::Bot,
            Section::Scheduled => IconType::CalendarClock,
            Section::Artifacts => IconType::Shapes,
            Section::Reviewer => IconType::GitPullRequest,
            Section::Security => IconType::Shield,
            Section::Usage => IconType::Gauge,
            Section::Settings => IconType::Settings,
        }
    }

    /// Where the rail sends you.
    pub fn route(self) -> Route {
        match self {
            Section::Chat => Route::ChatHome {},
            Section::Work => Route::Work {},
            Section::Bots => Route::Bots {},
            Section::Scheduled => Route::Scheduled {},
            Section::Artifacts => Route::Artifacts {},
            Section::Reviewer => Route::Reviewer {},
            Section::Security => Route::Security {},
            Section::Usage => Route::Usage {},
            Section::Settings => Route::Settings {
                section: DEFAULT_SETTINGS.to_owned(),
            },
        }
    }

    /// Whether the section has a sidebar beside its page.
    pub fn has_sidebar(self) -> bool {
        matches!(self, Section::Chat | Section::Work | Section::Settings)
    }
}

/// The section a path belongs to, if any.
pub fn section_for_path(path: &str) -> Option<Section> {
    let path = path.split(['?', '#']).next().unwrap_or(path);
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    Some(match first {
        "" | "work" | "repositories" | "projects" => Section::Work,
        "chat" | "chats" => Section::Chat,
        "bots" => Section::Bots,
        "scheduled" => Section::Scheduled,
        "artifacts" => Section::Artifacts,
        "reviewer" => Section::Reviewer,
        "security" => Section::Security,
        "usage" => Section::Usage,
        "settings" => Section::Settings,
        _ => return None,
    })
}

/// One settings page: its address, its label key, and for a page not
/// built yet, the key that says what it will hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsPage {
    pub slug: &'static str,
    pub label: &'static str,
    pub coming: Option<&'static str>,
}

/// The page `/settings` opens: the first one that is built.
pub const DEFAULT_SETTINGS: &str = "appearance";

/// The settings pages, in sidebar order: the sections of PRD 2.0 §15, with
/// the pages that predate it (skills, plugins, GitHub, archived sessions)
/// beside the section they belong to.
pub const SETTINGS: [SettingsPage; 38] = [
    SettingsPage {
        slug: "preferences",
        label: "settings.section.preferences",
        coming: Some("settings.coming.preferences"),
    },
    SettingsPage {
        slug: "appearance",
        label: "settings.section.appearance",
        coming: None,
    },
    SettingsPage {
        slug: "notifications",
        label: "settings.section.notifications",
        coming: None,
    },
    SettingsPage {
        slug: "shortcuts",
        label: "settings.section.shortcuts",
        coming: None,
    },
    SettingsPage {
        slug: "providers",
        label: "settings.section.providers",
        coming: None,
    },
    SettingsPage {
        slug: "models",
        label: "settings.section.models",
        coming: Some("settings.coming.models"),
    },
    SettingsPage {
        slug: "extensions",
        label: "settings.section.extensions",
        coming: None,
    },
    SettingsPage {
        slug: "skills",
        label: "settings.section.skills",
        coming: None,
    },
    SettingsPage {
        slug: "plugins",
        label: "settings.section.plugins",
        coming: None,
    },
    SettingsPage {
        slug: "projects",
        label: "settings.section.projects",
        coming: None,
    },
    SettingsPage {
        slug: "worktrees",
        label: "settings.section.worktrees",
        coming: Some("settings.coming.worktrees"),
    },
    SettingsPage {
        slug: "server",
        label: "settings.section.server",
        coming: None,
    },
    SettingsPage {
        slug: "pairing",
        label: "settings.section.pairing",
        coming: None,
    },
    SettingsPage {
        slug: "remote-control",
        label: "settings.section.remoteControl",
        coming: None,
    },
    SettingsPage {
        slug: "browser",
        label: "settings.section.browser",
        coming: Some("settings.coming.browser"),
    },
    SettingsPage {
        slug: "experimental",
        label: "settings.section.experimental",
        coming: Some("settings.coming.experimental"),
    },
    SettingsPage {
        slug: "about",
        label: "settings.section.about",
        coming: Some("settings.coming.about"),
    },
    SettingsPage {
        slug: "bots",
        label: "settings.section.bots",
        coming: Some("settings.coming.bots"),
    },
    SettingsPage {
        slug: "reviewer",
        label: "settings.section.reviewer",
        coming: None,
    },
    SettingsPage {
        slug: "security",
        label: "settings.section.security",
        coming: Some("settings.coming.security"),
    },
    SettingsPage {
        slug: "scheduler",
        label: "settings.section.scheduler",
        coming: Some("settings.coming.scheduler"),
    },
    SettingsPage {
        slug: "approvals",
        label: "settings.section.approvals",
        coming: Some("settings.coming.approvals"),
    },
    SettingsPage {
        slug: "connected-apps",
        label: "settings.section.connectedApps",
        coming: None,
    },
    SettingsPage {
        slug: "voice",
        label: "settings.section.voice",
        coming: None,
    },
    SettingsPage {
        slug: "github",
        label: "settings.section.github",
        coming: None,
    },
    SettingsPage {
        slug: "gitlab",
        label: "settings.section.gitlab",
        coming: None,
    },
    SettingsPage {
        slug: "mcp",
        label: "settings.section.mcpServers",
        coming: None,
    },
    SettingsPage {
        slug: "storage",
        label: "settings.section.storage",
        coming: Some("settings.coming.storage"),
    },
    SettingsPage {
        slug: "local-api",
        label: "settings.section.localApi",
        coming: None,
    },
    SettingsPage {
        slug: "usage",
        label: "settings.section.usage",
        coming: None,
    },
    SettingsPage {
        slug: "defaults",
        label: "settings.section.workSessions",
        coming: None,
    },
    SettingsPage {
        slug: "archived",
        label: "settings.section.archivedSessions",
        coming: None,
    },
    SettingsPage {
        slug: "webfetch",
        label: "settings.section.webfetch",
        coming: None,
    },
    SettingsPage {
        slug: "search",
        label: "settings.section.search",
        coming: None,
    },
    SettingsPage {
        slug: "widgets",
        label: "settings.section.widgets",
        coming: None,
    },
    SettingsPage {
        slug: "rules-memory",
        label: "settings.section.rulesMemory",
        coming: None,
    },
    SettingsPage {
        slug: "backup-export",
        label: "settings.section.backupExport",
        coming: None,
    },
    SettingsPage {
        slug: "diagnostics",
        label: "settings.section.diagnostics",
        coming: None,
    },
];

/// The settings page with `slug`.
pub fn settings_page(slug: &str) -> Option<SettingsPage> {
    SETTINGS.iter().copied().find(|page| page.slug == slug)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_belong_to_the_section_that_owns_them() {
        assert_eq!(section_for_path("/"), Some(Section::Work));
        assert_eq!(
            section_for_path("/projects/p1/sessions/s1"),
            Some(Section::Work)
        );
        assert_eq!(
            section_for_path("/repositories/p1/sessions/s1"),
            Some(Section::Work)
        );
        assert_eq!(section_for_path("/chats/c1?x=1"), Some(Section::Chat));
        assert_eq!(
            section_for_path("/settings/github"),
            Some(Section::Settings)
        );
        assert_eq!(section_for_path("/usage"), Some(Section::Usage));
        assert_eq!(section_for_path("/shared/t"), None);
        assert_eq!(section_for_path("/nope"), None);
    }

    #[test]
    fn every_section_opens_a_route_in_itself() {
        for section in Section::ALL {
            assert_eq!(
                section_for_path(&section.route().to_string()),
                Some(section)
            );
            assert!(i18n::has(section.label()), "{}", section.label());
        }
    }

    #[test]
    fn every_settings_page_has_a_label() {
        for page in SETTINGS {
            assert!(i18n::has(page.label), "{}", page.label);
            assert_eq!(settings_page(page.slug), Some(page));
            if let Some(coming) = page.coming {
                assert!(i18n::has(coming), "{coming}");
            }
        }
        assert_eq!(settings_page(DEFAULT_SETTINGS).unwrap().coming, None);
    }

    #[test]
    fn the_prd_sections_come_in_order() {
        // PRD 2.0 §15, in its order.
        const PRD: [&str; 29] = [
            "preferences",
            "appearance",
            "notifications",
            "shortcuts",
            "providers",
            "models",
            "extensions",
            "projects",
            "worktrees",
            "server",
            "pairing",
            "remote-control",
            "browser",
            "experimental",
            "about",
            "bots",
            "reviewer",
            "security",
            "scheduler",
            "approvals",
            "connected-apps",
            "mcp",
            "storage",
            "local-api",
            "usage",
            "defaults",
            "webfetch",
            "rules-memory",
            "backup-export",
        ];
        let at = |slug: &str| SETTINGS.iter().position(|p| p.slug == slug).unwrap();
        for pair in PRD.windows(2) {
            assert!(at(pair[0]) < at(pair[1]), "{} before {}", pair[0], pair[1]);
        }
    }
}
