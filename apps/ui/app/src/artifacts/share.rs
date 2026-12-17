//! Sharing an artifact by link (issue #458): the panel on each card that
//! makes the link with a role, changes the role, copies the link and
//! revokes it, and the page the link opens. A viewer sees the page; a
//! commenter also reads and leaves comments; an editor also changes the
//! page's source and publishes it as a new version. The host checks the
//! role on every request, so the page only hides what the host refuses.

use dioxus::prelude::*;
use protocol::types::{
    ArtifactComment, ArtifactShare, EditSharedArtifactRequest, NewArtifactCommentRequest,
    ShareArtifactRequest, ShareRole, SharedArtifact, SharedArtifactSource,
};

use super::comments::threads;
use crate::host::use_host;
use crate::i18n::{relative, t, tf};
use crate::messages::host_error;
use crate::settings::{DANGER, GHOST, INPUT, PRIMARY, SELECT};
use crate::shell::encode;
use crate::views::copy_button::CopyButton;
use components::icon::{Icon, IconType};

const PANEL: &str = "absolute right-0 top-full z-30 mt-1 flex w-80 flex-col gap-3 rounded-lg border bg-popover p-3 text-popover-foreground shadow-md";
const AREA: &str = "min-h-24 w-full rounded-md border border-input bg-transparent px-3 py-2 text-sm shadow-xs outline-none focus-visible:ring-2 focus-visible:ring-ring";
const FIELD: &str = "flex flex-col gap-1 text-sm";

/// The roles in the order the panel offers them, with their label keys.
pub const ROLES: [(ShareRole, &str); 3] = [
    (ShareRole::Viewer, "artifacts.share.role.viewer"),
    (ShareRole::Commenter, "artifacts.share.role.commenter"),
    (ShareRole::Editor, "artifacts.share.role.editor"),
];

/// The value a role has in the select.
pub fn role_value(role: ShareRole) -> &'static str {
    role.as_str()
}

/// The label of a role, in the user's language.
pub fn role_label(role: ShareRole) -> String {
    ROLES
        .iter()
        .find(|(r, _)| *r == role)
        .map(|(_, key)| t(key))
        .unwrap_or_default()
}

fn owned_path(artifact_id: &str) -> String {
    format!("/api/artifacts/{}/share", encode(artifact_id))
}

fn shared_path(token: &str) -> String {
    format!("/api/shared/artifacts/{}", encode(token))
}

/// The address a link to an artifact opens in the app.
pub fn artifact_share_url(origin: &str, token: &str) -> String {
    format!(
        "{}/shared/a/{}",
        origin.trim_end_matches('/'),
        encode(token)
    )
}

/// A card's Share button and its panel. `onshared` says whether the
/// artifact has a link after a change, so the card can show the globe.
#[component]
pub fn ShareArtifactButton(
    artifact_id: String,
    title: String,
    shared: bool,
    onshared: EventHandler<bool>,
) -> Element {
    let host = use_host();
    let mut open = use_signal(|| false);
    let mut share = use_signal(|| None::<ArtifactShare>);
    let mut role = use_signal(|| ShareRole::Viewer);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<(bool, String)>);
    // The link is read when the panel first opens, not for every card.
    let mut read = use_signal(|| false);
    let id_for_read = artifact_id.clone();
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            let id = id_for_read.clone();
            let wanted = open() && !read();
            async move {
                if !wanted {
                    return;
                }
                read.set(true);
                match host.get::<Option<ArtifactShare>>(&owned_path(&id)).await {
                    Ok(found) => {
                        if let Some(found) = &found {
                            role.set(found.role);
                        }
                        share.set(found);
                    }
                    Err(e) => note.set(Some((false, host_error(&e)))),
                }
            }
        }
    });
    let save = {
        let host = host.clone();
        let id = artifact_id.clone();
        move |_| {
            let host = host.clone();
            let id = id.clone();
            busy.set(true);
            note.set(None);
            spawn(async move {
                let body = ShareArtifactRequest { role: role() };
                match host.post::<_, ArtifactShare>(&owned_path(&id), &body).await {
                    Ok(made) => {
                        share.set(Some(made));
                        onshared.call(true);
                    }
                    Err(e) => note.set(Some((
                        false,
                        tf(
                            "artifacts.share.couldNotShare",
                            &[("error", &host_error(&e))],
                        ),
                    ))),
                }
                busy.set(false);
            });
        }
    };
    let revoke = {
        let host = host.clone();
        let id = artifact_id.clone();
        move |_| {
            let host = host.clone();
            let id = id.clone();
            busy.set(true);
            note.set(None);
            spawn(async move {
                match host.delete(&owned_path(&id)).await {
                    Ok(()) => {
                        share.set(None);
                        onshared.call(false);
                        note.set(Some((true, t("artifacts.share.revoked"))));
                    }
                    Err(e) => note.set(Some((
                        false,
                        tf(
                            "artifacts.share.couldNotRevoke",
                            &[("error", &host_error(&e))],
                        ),
                    ))),
                }
                busy.set(false);
            });
        }
    };
    let current = share();
    let url = current
        .as_ref()
        .map(|s| artifact_share_url(host.base(), &s.token));
    let changed = current.as_ref().is_some_and(|s| s.role != role());
    let heading = tf("artifacts.share.heading", &[("title", &title)]);
    let button = if shared || current.is_some() {
        t("artifacts.share.shared")
    } else {
        t("artifacts.share.share")
    };
    rsx! {
        div { class: "relative",
            button {
                r#type: "button",
                class: GHOST,
                aria_expanded: open(),
                aria_haspopup: "dialog",
                "data-action": "share-artifact",
                onclick: move |_| open.toggle(),
                Icon { icon: IconType::Share2, class: "size-3.5" }
                "{button}"
            }
            if open() {
                div {
                    role: "dialog",
                    aria_label: "{heading}",
                    class: PANEL,
                    onkeydown: move |e: KeyboardEvent| {
                        if e.key() == Key::Escape {
                            open.set(false);
                        }
                    },
                    div { class: "flex flex-col gap-1",
                        p { class: "text-sm font-medium", "{heading}" }
                        p { class: "text-xs text-muted-foreground", {t("artifacts.share.explain")} }
                    }
                    label { class: FIELD,
                        {t("artifacts.share.roleLabel")}
                        select {
                            class: SELECT,
                            "data-role-select": "true",
                            value: role_value(role()),
                            onchange: move |e| role.set(ShareRole::parse(&e.value())),
                            for (option , key) in ROLES {
                                option { value: role_value(option), selected: option == role(), {t(key)} }
                            }
                        }
                    }
                    if let Some(url) = url {
                        div { class: "flex items-center gap-2",
                            input {
                                class: INPUT,
                                readonly: true,
                                value: "{url}",
                                aria_label: t("artifacts.share.link"),
                            }
                            CopyButton { text: url.clone(), label: t("artifacts.share.copy") }
                        }
                        div { class: "flex flex-wrap gap-2",
                            if changed {
                                button { r#type: "button", class: PRIMARY, disabled: busy(), "data-action": "update-share", onclick: save,
                                    {t("artifacts.share.update")}
                                }
                            }
                            button { r#type: "button", class: DANGER, disabled: busy(), "data-action": "revoke-share", onclick: revoke,
                                {t("artifacts.share.revoke")}
                            }
                        }
                    } else {
                        button { r#type: "button", class: "{PRIMARY} self-start", disabled: busy(), "data-action": "create-share", onclick: save,
                            {t("artifacts.share.create")}
                        }
                    }
                    if let Some((ok, text)) = note() {
                        p { role: if ok { "status" } else { "alert" }, class: if ok { "text-xs" } else { "text-xs text-destructive" }, "{text}" }
                    }
                }
            }
        }
    }
}

/// What the shared page knows about its link.
#[derive(Clone, Debug, PartialEq)]
enum About {
    Reading,
    Found(SharedArtifact),
    Gone,
}

/// `/shared/a/:token`: an artifact opened through its link.
#[component]
pub fn SharedArtifactPage(token: ReadSignal<String>) -> Element {
    let host = use_host();
    let mut about = use_signal(|| About::Reading);
    let _read = use_resource({
        let host = host.clone();
        move || {
            let host = host.clone();
            let token = token();
            async move {
                match host.get::<SharedArtifact>(&shared_path(&token)).await {
                    Ok(found) => about.set(About::Found(found)),
                    Err(_) => about.set(About::Gone),
                }
            }
        }
    });
    rsx! {
        SharedArtifactView {
            token: token(),
            base: host.base().to_owned(),
            about: match about() {
                About::Found(found) => Some(found),
                _ => None,
            },
            gone: about() == About::Gone,
            onchange: move |next| about.set(About::Found(next)),
        }
    }
}

/// The shared page as drawn: the page, then the comments and the source
/// when the role allows them.
#[component]
pub fn SharedArtifactView(
    token: String,
    base: String,
    about: Option<SharedArtifact>,
    gone: bool,
    onchange: EventHandler<SharedArtifact>,
) -> Element {
    if gone {
        return rsx! {
            main { class: "flex h-svh items-center justify-center p-6 text-sm text-muted-foreground",
                {t("artifacts.share.page.gone")}
            }
        };
    }
    let Some(found) = about else {
        return rsx! {
            main { class: "flex h-svh items-center justify-center p-6 text-sm text-muted-foreground",
                {t("artifacts.share.page.reading")}
            }
        };
    };
    let page = format!("{}{}/page", base.trim_end_matches('/'), shared_path(&token));
    let role = role_label(found.role);
    let edited = relative(found.updated_at);
    rsx! {
        main { class: "flex min-h-svh flex-col gap-4 p-4", "data-role": "{role_value(found.role)}",
            header { class: "flex flex-wrap items-center gap-2",
                h1 { class: "min-w-0 flex-1 truncate text-lg font-semibold", "{found.title}" }
                span { class: "rounded-full border px-2 py-0.5 text-xs", "{role}" }
                span { class: "text-xs text-muted-foreground",
                    {tf("artifacts.share.page.edited", &[("when", &edited)])}
                }
            }
            iframe {
                // The page runs sandboxed in an origin of its own, as when
                // it is opened from the Artifacts screen.
                key: "{found.version}",
                class: "min-h-[60vh] w-full flex-1 rounded-lg border bg-white",
                src: "{page}",
                title: "{found.title}",
                "sandbox": "allow-scripts",
            }
            if found.role.can_edit() {
                SourceEditor { token: token.clone(), onchange }
            }
            if found.role.can_comment() {
                Comments { token: token.clone() }
            }
        }
    }
}

/// The comments on a shared artifact and the form to leave one.
#[component]
fn Comments(token: String) -> Element {
    let host = use_host();
    let mut comments = use_signal(Vec::<ArtifactComment>::new);
    let mut author = use_signal(String::new);
    let mut body = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut error = use_signal(|| None::<String>);
    let path = format!("{}/comments", shared_path(&token));
    let _read = use_resource({
        let host = host.clone();
        let path = path.clone();
        move || {
            let host = host.clone();
            let path = path.clone();
            async move {
                if let Ok(found) = host.get::<Vec<ArtifactComment>>(&path).await {
                    comments.set(found);
                }
            }
        }
    });
    let send = {
        let host = host.clone();
        move |e: FormEvent| {
            e.prevent_default();
            if author().trim().is_empty() || body().trim().is_empty() {
                error.set(Some(t("artifacts.share.comments.needed")));
                return;
            }
            let host = host.clone();
            let path = path.clone();
            busy.set(true);
            error.set(None);
            spawn(async move {
                let request = NewArtifactCommentRequest {
                    author: author(),
                    body: body(),
                    parent_id: None,
                };
                match host.post::<_, ArtifactComment>(&path, &request).await {
                    Ok(left) => {
                        comments.write().push(left);
                        body.set(String::new());
                    }
                    Err(e) => error.set(Some(host_error(&e))),
                }
                busy.set(false);
            });
        }
    };
    let list = comments();
    rsx! {
        section { class: "flex flex-col gap-3", aria_labelledby: COMMENTS_ID,
            h2 { id: COMMENTS_ID, class: "text-sm font-semibold", {t("artifacts.share.comments.heading")} }
            if list.is_empty() {
                p { class: "text-sm text-muted-foreground", {t("artifacts.share.comments.none")} }
            }
            ul { class: "flex flex-col gap-2",
                for thread in threads(&list) {
                    li { key: "{thread.first.id}", class: "flex flex-col gap-2 rounded-md border p-2 text-sm",
                        SharedComment { comment: thread.first.clone() }
                        if thread.first.resolved {
                            p { class: "text-xs text-muted-foreground", {t("artifacts.comments.resolved")} }
                        }
                        for reply in thread.replies.iter() {
                            div { key: "{reply.id}", class: "ml-3 border-l pl-2",
                                SharedComment { comment: reply.clone() }
                            }
                        }
                    }
                }
            }
            form { class: "flex flex-col gap-2", onsubmit: send,
                label { class: FIELD,
                    {t("artifacts.share.comments.name")}
                    input { class: INPUT, value: "{author}", oninput: move |e| author.set(e.value()) }
                }
                label { class: FIELD,
                    {t("artifacts.share.comments.comment")}
                    textarea { class: AREA, rows: 3, value: "{body}", oninput: move |e| body.set(e.value()) }
                }
                if let Some(why) = error() {
                    p { role: "alert", class: "text-xs text-destructive", "{why}" }
                }
                button { r#type: "submit", class: "{PRIMARY} self-start", disabled: busy(),
                    {t("artifacts.share.comments.send")}
                }
            }
        }
    }
}

/// One comment as the shared page shows it.
#[component]
fn SharedComment(comment: ArtifactComment) -> Element {
    // Whoever opens the link is not the owner, so the owner's comments
    // carry the owner's role, not "You".
    let who = if comment.by_owner {
        t("artifacts.comments.owner")
    } else {
        comment.author.clone()
    };
    rsx! {
        p { class: "text-xs text-muted-foreground",
            {tf("artifacts.share.comments.by", &[("author", &who), ("when", &relative(comment.created_at))])}
        }
        p { class: "whitespace-pre-wrap", "{comment.body}" }
    }
}

// i18n: not translatable (element ids)
const COMMENTS_ID: &str = "shared-artifact-comments";
const SOURCE_ID: &str = "shared-artifact-source";

/// The page's source, for an editor link, published as a new version.
#[component]
fn SourceEditor(token: String, onchange: EventHandler<SharedArtifact>) -> Element {
    let host = use_host();
    let mut source = use_signal(|| None::<SharedArtifactSource>);
    let mut html = use_signal(String::new);
    let mut busy = use_signal(|| false);
    let mut note = use_signal(|| None::<(bool, String)>);
    let path = format!("{}/source", shared_path(&token));
    let _read = use_resource({
        let host = host.clone();
        let path = path.clone();
        move || {
            let host = host.clone();
            let path = path.clone();
            async move {
                if let Ok(found) = host.get::<SharedArtifactSource>(&path).await {
                    html.set(found.html.clone());
                    source.set(Some(found));
                }
            }
        }
    });
    let publish = {
        let host = host.clone();
        move |_| {
            let Some(base) = source() else { return };
            let host = host.clone();
            let path = path.clone();
            busy.set(true);
            note.set(None);
            spawn(async move {
                let request = EditSharedArtifactRequest {
                    html: html(),
                    base_version: base.version,
                };
                match host.put::<_, SharedArtifact>(&path, &request).await {
                    Ok(next) => {
                        source.set(Some(SharedArtifactSource {
                            html: request.html,
                            version: next.version,
                        }));
                        note.set(Some((
                            true,
                            tf(
                                "artifacts.share.source.published",
                                &[("version", &next.version.to_string())],
                            ),
                        )));
                        onchange.call(next);
                    }
                    Err(e) => note.set(Some((false, host_error(&e)))),
                }
                busy.set(false);
            });
        }
    };
    rsx! {
        section { class: "flex flex-col gap-2", aria_labelledby: SOURCE_ID,
            h2 { id: SOURCE_ID, class: "text-sm font-semibold", {t("artifacts.share.source.heading")} }
            p { class: "text-xs text-muted-foreground", {t("artifacts.share.source.explain")} }
            if source().is_some() {
                textarea {
                    class: "{AREA} font-mono",
                    rows: 12,
                    aria_label: t("artifacts.share.source.heading"),
                    value: "{html}",
                    oninput: move |e| html.set(e.value()),
                }
                button { r#type: "button", class: "{PRIMARY} self-start", disabled: busy(), "data-action": "publish-source", onclick: publish,
                    {t("artifacts.share.source.publish")}
                }
            } else {
                p { class: "text-sm text-muted-foreground", {t("artifacts.share.page.reading")} }
            }
            if let Some((ok, text)) = note() {
                p { role: if ok { "status" } else { "alert" }, class: if ok { "text-xs" } else { "text-xs text-destructive" }, "{text}" }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protocol::types::ArtifactKind;

    fn shared(role: ShareRole) -> SharedArtifact {
        SharedArtifact {
            title: "Roadmap".into(),
            kind: ArtifactKind::Doc,
            version: 2,
            updated_at: 0,
            role,
        }
    }

    fn render(about: Option<SharedArtifact>, gone: bool) -> String {
        #[derive(Props, Clone, PartialEq)]
        struct P {
            about: Option<SharedArtifact>,
            gone: bool,
        }
        fn app(p: P) -> Element {
            crate::capabilities::use_platform_provider();
            crate::i18n::use_language_provider();
            use_context_provider(crate::host::offline_host);
            rsx! {
                SharedArtifactView {
                    token: "t1".to_string(),
                    base: "http://host".to_string(),
                    about: p.about,
                    gone: p.gone,
                    onchange: |_| {},
                }
            }
        }
        let mut dom = VirtualDom::new_with_props(app, P { about, gone });
        dom.rebuild_in_place();
        dioxus_ssr::render(&dom)
    }

    #[test]
    fn the_link_opens_the_app_s_shared_artifact_page() {
        assert_eq!(
            artifact_share_url("http://host:3000/", "abc"),
            "http://host:3000/shared/a/abc"
        );
    }

    #[test]
    fn a_viewer_sees_the_page_and_no_comments_or_source() {
        let html = render(Some(shared(ShareRole::Viewer)), false);
        assert!(html.contains("http://host/api/shared/artifacts/t1/page"));
        assert!(html.contains("data-role=\"viewer\""));
        assert!(!html.contains(COMMENTS_ID));
        assert!(!html.contains(SOURCE_ID));
    }

    #[test]
    fn a_commenter_gets_comments_and_an_editor_also_the_source() {
        let commenter = render(Some(shared(ShareRole::Commenter)), false);
        assert!(commenter.contains(COMMENTS_ID));
        assert!(!commenter.contains(SOURCE_ID));
        let editor = render(Some(shared(ShareRole::Editor)), false);
        assert!(editor.contains(COMMENTS_ID));
        assert!(editor.contains(SOURCE_ID));
    }

    #[test]
    fn a_revoked_link_says_so() {
        let html = render(None, true);
        assert!(html.contains(&t("artifacts.share.page.gone")));
        assert!(!html.contains("iframe"));
    }

    #[test]
    fn every_role_has_a_label() {
        for (role, _) in ROLES {
            assert!(!role_label(role).is_empty());
        }
    }
}
