//! The root component and routes.

use dioxus::prelude::*;

use crate::pages::PageNotFound;
use crate::session::page::SessionPage;
use crate::shell::Shell;
use crate::shell::sections::DEFAULT_SETTINGS;
use crate::views::Gallery;

const TAILWIND: Asset = asset!("/assets/tailwind.css");

/// The routes of the app: every address the React app answers, inside the
/// shell (Issue #621), and the shared view and component gallery outside it.
#[derive(Clone, Debug, PartialEq, Routable)]
#[rustfmt::skip]
pub enum Route {
    /// A shared session opens without the shell.
    #[route("/shared/:token")]
    Shared { token: String },
    /// An artifact opened through its link (issue #458).
    #[route("/shared/a/:token")]
    SharedArtifact { token: String },
    /// A pairing link opened in a browser (issue #635).
    #[route("/pair?:code")]
    Pair { code: String },
    /// The component gallery (Issue #620).
    #[route("/gallery")]
    GalleryIndex {},
    #[route("/gallery/:component")]
    Gallery { component: String },
    // Projects are called Repositories now (#499); old links still work.
    #[redirect("/projects/:id", |id: String| Route::Project { id })]
    #[redirect("/projects/:id/sessions/:session_id", |id: String, session_id: String| Route::ProjectSession { id, session_id })]
    #[layout(Shell)]
        #[route("/")]
        Home {},
        #[route("/work")]
        Work {},
        #[route("/work/views/:id")]
        WorkView { id: String },
        #[route("/work/:page")]
        WorkSpace { page: String },
        #[route("/chat")]
        ChatHome {},
        #[route("/chats/:session_id")]
        Chat { session_id: String },
        #[route("/chat/discover")]
        Discover {},
        #[route("/chat/scratchpads")]
        Scratchpads {},
        #[route("/chat/scratchpads/:id")]
        Scratchpad { id: String },
        #[route("/repositories/:id")]
        Project { id: String },
        #[route("/repositories/:id/sessions/:session_id")]
        ProjectSession { id: String, session_id: String },
        #[route("/scheduled")]
        Scheduled {},
        #[route("/bots")]
        Bots {},
        #[route("/bots/:id")]
        BotChat { id: String },
        #[route("/bot-channels")]
        BotChannels {},
        #[route("/bot-channels/:id")]
        BotChannel { id: String },
        #[route("/bot-gateways")]
        BotGateways {},
        #[route("/playbooks")]
        Playbooks {},
        #[route("/artifacts")]
        Artifacts {},
        #[route("/reviewer")]
        Reviewer {},
        #[route("/security")]
        Security {},
        #[route("/security/:section")]
        SecuritySection { section: String },
        #[route("/usage")]
        Usage {},
        #[route("/settings")]
        SettingsIndex {},
        #[route("/settings/:section")]
        Settings { section: String },
        #[route("/:..segments")]
        NotFound { segments: Vec<String> },
}

#[component]
pub fn App() -> Element {
    crate::capabilities::use_platform_provider();
    crate::host::use_host_provider();
    crate::i18n::use_language_provider();
    crate::shell::prefs::use_shell_prefs_provider();
    crate::usage::tray::use_usage_tray();
    rsx! {
        // i18n: not translatable (the product name).
        document::Title { "Ingenious" }
        document::Link { rel: "stylesheet", href: TAILWIND }
        Router::<Route> {}
    }
}

#[component]
fn GalleryIndex() -> Element {
    rsx! { Gallery { component: String::new() } }
}

#[component]
fn Shared(token: ReadSignal<String>) -> Element {
    rsx! { crate::share::SharedSessionPage { token } }
}

#[component]
fn SharedArtifact(token: ReadSignal<String>) -> Element {
    rsx! { crate::artifacts::share::SharedArtifactPage { token } }
}

#[component]
fn Pair(code: String) -> Element {
    rsx! { crate::pairing::PairPage { code } }
}

#[component]
fn Home() -> Element {
    rsx! { crate::onboarding::EmptyMainView {} }
}

#[component]
fn Work() -> Element {
    rsx! { crate::work::WorkPage {} }
}

#[component]
fn WorkView(id: String) -> Element {
    rsx! { crate::work::WorkViewPage { id } }
}

#[component]
fn WorkSpace(page: String) -> Element {
    rsx! { crate::work::sidebar::WorkspacePageView { page } }
}

#[component]
fn ChatHome() -> Element {
    rsx! { crate::session::page::ChatHome {} }
}

#[component]
fn Chat(session_id: ReadSignal<String>) -> Element {
    rsx! { SessionPage { session_id, chat: true } }
}

#[component]
fn Discover() -> Element {
    rsx! { crate::discover::DiscoverPage {} }
}

#[component]
fn Scratchpads() -> Element {
    rsx! { crate::scratchpad::ScratchpadsPage {} }
}

#[component]
fn Scratchpad(id: ReadSignal<String>) -> Element {
    rsx! { crate::scratchpad::ScratchpadPage { id } }
}

#[component]
fn Project(id: String) -> Element {
    rsx! { crate::workspace::workbench::Workbench { key: "{id}", project_id: id.clone() } }
}

#[component]
fn ProjectSession(id: String, session_id: ReadSignal<String>) -> Element {
    let _ = id;
    rsx! { SessionPage { session_id } }
}

#[component]
fn Scheduled() -> Element {
    rsx! { crate::scheduled::page::SchedulesPage {} }
}

#[component]
fn Bots() -> Element {
    rsx! { crate::bots::roster::BotsPage {} }
}

#[component]
fn BotChat(id: ReadSignal<String>) -> Element {
    rsx! { crate::bots::chat::BotChatPage { id } }
}

#[component]
fn BotChannels() -> Element {
    rsx! { crate::bots::channels::ChannelsPage {} }
}

#[component]
fn BotChannel(id: ReadSignal<String>) -> Element {
    rsx! { crate::bots::channels::BotChannelPage { id } }
}

#[component]
fn BotGateways() -> Element {
    rsx! { crate::bots::gateways::GatewaysPage {} }
}

#[component]
fn Playbooks() -> Element {
    rsx! { crate::playbooks::runner::PlaybooksPage {} }
}

#[component]
fn Artifacts() -> Element {
    rsx! { crate::artifacts::page::ArtifactsPage {} }
}

#[component]
fn Reviewer() -> Element {
    rsx! { crate::reviewer::ReviewerPage {} }
}

#[component]
fn Security() -> Element {
    rsx! { crate::security::SecurityPage { section: crate::security::overview_slug() } }
}

#[component]
fn SecuritySection(section: String) -> Element {
    rsx! { crate::security::SecurityPage { section } }
}

#[component]
fn Usage() -> Element {
    rsx! { crate::usage::UsagePage {} }
}

/// `/settings` opens the first settings page.
#[component]
fn SettingsIndex() -> Element {
    let nav = navigator();
    use_effect(move || {
        nav.replace(Route::Settings {
            section: DEFAULT_SETTINGS.to_owned(),
        });
    });
    rsx! {}
}

#[component]
fn Settings(section: String) -> Element {
    rsx! { crate::settings::SettingsView { section } }
}

#[component]
fn NotFound(segments: Vec<String>) -> Element {
    let _ = segments;
    rsx! { PageNotFound {} }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_react_address_parses_to_its_route() {
        let cases = [
            ("/", Route::Home {}),
            ("/work", Route::Work {}),
            ("/chat", Route::ChatHome {}),
            (
                "/chats/c1",
                Route::Chat {
                    session_id: "c1".into(),
                },
            ),
            ("/chat/discover", Route::Discover {}),
            ("/chat/scratchpads", Route::Scratchpads {}),
            (
                "/chat/scratchpads/s1",
                Route::Scratchpad { id: "s1".into() },
            ),
            ("/repositories/p1", Route::Project { id: "p1".into() }),
            (
                "/repositories/p1/sessions/s1",
                Route::ProjectSession {
                    id: "p1".into(),
                    session_id: "s1".into(),
                },
            ),
            ("/scheduled", Route::Scheduled {}),
            ("/bots", Route::Bots {}),
            ("/bots/b1", Route::BotChat { id: "b1".into() }),
            ("/bot-channels", Route::BotChannels {}),
            ("/bot-channels/c1", Route::BotChannel { id: "c1".into() }),
            ("/bot-gateways", Route::BotGateways {}),
            ("/playbooks", Route::Playbooks {}),
            ("/artifacts", Route::Artifacts {}),
            ("/reviewer", Route::Reviewer {}),
            ("/security", Route::Security {}),
            (
                "/security/threats",
                Route::SecuritySection {
                    section: "threats".into(),
                },
            ),
            ("/usage", Route::Usage {}),
            ("/settings", Route::SettingsIndex {}),
            (
                "/settings/github",
                Route::Settings {
                    section: "github".into(),
                },
            ),
            ("/shared/t1", Route::Shared { token: "t1".into() }),
            ("/shared/a/t1", Route::SharedArtifact { token: "t1".into() }),
        ];
        for (path, route) in cases {
            assert_eq!(path.parse::<Route>().ok(), Some(route.clone()), "{path}");
            assert_eq!(route.to_string(), path);
        }
        // Old project addresses open the same page under its new name.
        for (old, new) in [
            ("/projects/p1", "/repositories/p1"),
            ("/projects/p1/sessions/s1", "/repositories/p1/sessions/s1"),
        ] {
            assert_eq!(old.parse::<Route>().unwrap().to_string(), new);
        }
        assert!(matches!(
            "/nowhere/at/all".parse::<Route>(),
            Ok(Route::NotFound { .. })
        ));
    }
}
