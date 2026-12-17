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
                section: SETTINGS[0].slug.to_owned(),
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
        "" | "work" | "projects" => Section::Work,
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

/// One settings page: its address and its label key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsPage {
    pub slug: &'static str,
    pub label: &'static str,
}

/// The settings pages, in sidebar order.
pub const SETTINGS: [SettingsPage; 13] = [
    SettingsPage {
        slug: "appearance",
        label: "settings.section.appearance",
    },
    SettingsPage {
        slug: "notifications",
        label: "settings.section.notifications",
    },
    SettingsPage {
        slug: "providers",
        label: "settings.section.providers",
    },
    SettingsPage {
        slug: "defaults",
        label: "settings.section.sessionDefaults",
    },
    SettingsPage {
        slug: "shortcuts",
        label: "settings.section.shortcuts",
    },
    SettingsPage {
        slug: "projects",
        label: "settings.section.projects",
    },
    SettingsPage {
        slug: "skills",
        label: "settings.section.skills",
    },
    SettingsPage {
        slug: "mcp",
        label: "settings.section.mcpServers",
    },
    SettingsPage {
        slug: "plugins",
        label: "settings.section.plugins",
    },
    SettingsPage {
        slug: "extensions",
        label: "settings.section.extensions",
    },
    SettingsPage {
        slug: "github",
        label: "settings.section.github",
    },
    SettingsPage {
        slug: "archived",
        label: "settings.section.archivedSessions",
    },
    SettingsPage {
        slug: "server",
        label: "settings.section.server",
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
        }
    }
}
