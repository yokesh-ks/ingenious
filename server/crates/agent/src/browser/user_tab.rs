//! Use my browser (PRD §6.1 Browser, ADR 0024): the agent works in a new
//! tab of the user's running Chrome or Edge, with the user's sign-ins,
//! over the DevTools Protocol. The connection reaches the whole browser,
//! so everything goes through two checks: [`UserBrowser`] only opens,
//! attaches to and closes tabs on the session's [`AllowList`], and a tab's
//! connection only sends the page methods in [`TAB_METHODS`]. The agent
//! has no way to list, read or act on a tab it did not open.

use std::{
    collections::HashSet,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};

use serde_json::{json, Value};

use super::{
    cdp::{Cdp, Gate},
    Browser, BrowserBackend,
};

/// Why no tab could be opened, and what the user can do.
pub const NOT_REACHABLE: &str = "Use my browser is on, but Ingenious cannot reach your browser. \
In Chrome or Edge, open chrome://inspect/#remote-debugging (edge://inspect/#remote-debugging in \
Edge), allow remote debugging for this browser, and try again. Or turn off Use my browser in the \
session's sandbox settings to use the agent's own browser.";

/// The methods a tab of the user's browser may be sent: the page driver's
/// own (reading, clicking, typing, scrolling, screenshots and the live
/// view). Nothing here reaches past the tab: no target listing, no
/// browser-wide cookies or storage, no other tab.
pub const TAB_METHODS: &[&str] = &[
    "Page.enable",
    "Page.navigate",
    "Page.addScriptToEvaluateOnNewDocument",
    "Page.removeScriptToEvaluateOnNewDocument",
    "Page.captureScreenshot",
    "Page.getLayoutMetrics",
    "Page.startScreencast",
    "Page.stopScreencast",
    "Page.screencastFrameAck",
    "Accessibility.enable",
    "Accessibility.getFullAXTree",
    "Runtime.evaluate",
    "Runtime.callFunctionOn",
    "DOM.resolveNode",
    "DOM.scrollIntoViewIfNeeded",
    "DOM.getBoxModel",
    "DOM.focus",
    "Input.dispatchMouseEvent",
    "Input.dispatchKeyEvent",
    "Input.insertText",
];

/// The id of the banner element the agent's tab shows.
const BANNER_ID: &str = "__ingenious_agent_banner";

/// Shows "the agent is controlling this tab" across the top of the tab's
/// page, in every document it loads. It is hidden from the accessibility
/// tree, so the agent does not read it as part of the page, and lets
/// clicks through. Built with DOM calls, which pages that forbid
/// `innerHTML` still allow.
fn banner_script() -> String {
    format!(
        "(() => {{\
           if (window.top !== window) return;\
           const add = () => {{\
             if (document.getElementById('{BANNER_ID}')) return;\
             const host = document.createElement('div');\
             host.id = '{BANNER_ID}';\
             host.setAttribute('aria-hidden', 'true');\
             host.style.cssText = 'all:initial;position:fixed;top:0;left:0;right:0;z-index:2147483647;pointer-events:none';\
             const bar = document.createElement('div');\
             bar.textContent = 'Ingenious: the agent is controlling this tab';\
             bar.style.cssText = 'font:600 12px system-ui,sans-serif;background:#e5ad1c;color:#1a1a1a;padding:4px 8px;text-align:center';\
             host.attachShadow({{ mode: 'closed' }}).appendChild(bar);\
             document.documentElement.appendChild(host);\
           }};\
           if (document.documentElement) add();\
           else document.addEventListener('readystatechange', add, {{ once: true }});\
         }})()"
    )
}

fn remove_banner_script() -> String {
    format!("document.getElementById('{BANNER_ID}')?.remove()")
}

/// Where Ingenious looks for the user's running browser.
#[derive(Debug, Clone)]
pub enum Locator {
    /// Browsers' user-data folders. A running Chrome or Edge that allows
    /// remote debugging writes its DevTools address to a
    /// `DevToolsActivePort` file there.
    Profiles(Vec<PathBuf>),
    /// A DevTools WebSocket address, such as a test's fake browser.
    Address(String),
}

impl Default for Locator {
    fn default() -> Self {
        Self::Profiles(known_profiles())
    }
}

impl Locator {
    /// The browser-wide DevTools addresses to try, in order; empty when
    /// no browser allows remote debugging.
    pub fn addresses(&self) -> Vec<String> {
        match self {
            Self::Address(address) => vec![address.clone()],
            Self::Profiles(dirs) => dirs.iter().filter_map(|dir| active_port(dir)).collect(),
        }
    }
}

/// The user-data folders of Chrome, Edge and Chromium on this OS.
pub fn known_profiles() -> Vec<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    if cfg!(target_os = "windows") {
        let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) else {
            return vec![];
        };
        [
            "Google/Chrome/User Data",
            "Google/Chrome Beta/User Data",
            "Microsoft/Edge/User Data",
            "Chromium/User Data",
        ]
        .iter()
        .map(|dir| local.join(dir))
        .collect()
    } else if cfg!(target_os = "macos") {
        let Some(home) = home else { return vec![] };
        let support = home.join("Library/Application Support");
        [
            "Google/Chrome",
            "Google/Chrome Beta",
            "Microsoft Edge",
            "Chromium",
        ]
        .iter()
        .map(|dir| support.join(dir))
        .collect()
    } else {
        let Some(home) = home else { return vec![] };
        let config = home.join(".config");
        [
            "google-chrome",
            "google-chrome-beta",
            "microsoft-edge",
            "chromium",
        ]
        .iter()
        .map(|dir| config.join(dir))
        .collect()
    }
}

/// The address in `dir`'s `DevToolsActivePort`, when it has one.
fn active_port(dir: &Path) -> Option<String> {
    parse_active_port(&std::fs::read_to_string(dir.join("DevToolsActivePort")).ok()?)
}

/// A `DevToolsActivePort` file's first line is the port and its second
/// the browser's DevTools path; the browser listens on loopback only.
pub fn parse_active_port(text: &str) -> Option<String> {
    let mut lines = text.lines();
    let port: u16 = lines.next()?.trim().parse().ok()?;
    let path = lines.next()?.trim();
    (port != 0 && path.starts_with("/devtools/browser/"))
        .then(|| format!("ws://127.0.0.1:{port}{path}"))
}

/// Only a browser on this machine is ever connected to.
fn is_loopback(address: &str) -> bool {
    ["ws://127.0.0.1:", "ws://localhost:", "ws://[::1]:"]
        .iter()
        .any(|prefix| address.starts_with(prefix))
}

/// The tabs a session's agent opened in the user's browser. Every request
/// to a tab is checked against it.
#[derive(Debug, Clone, Default)]
pub struct AllowList(Arc<Mutex<HashSet<String>>>);

impl AllowList {
    pub fn allows(&self, target: &str) -> bool {
        self.0.lock().unwrap().contains(target)
    }

    fn add(&self, target: &str) {
        self.0.lock().unwrap().insert(target.to_string());
    }

    fn remove(&self, target: &str) {
        self.0.lock().unwrap().remove(target);
    }
}

/// Refuses a request to `target` once it is off the allow-list, and any
/// method outside [`TAB_METHODS`].
fn tab_gate(allowed: AllowList, target: String) -> Gate {
    Arc::new(move |method: &str| {
        if !allowed.allows(&target) {
            return Err("this tab is no longer the agent's to use".into());
        }
        if !TAB_METHODS.contains(&method) {
            return Err(format!(
                "{method} is not allowed in a tab of the user's browser"
            ));
        }
        Ok(())
    })
}

/// A connection to the user's browser that can only open new tabs and
/// attach to or close the ones it opened.
pub struct UserBrowser {
    root: Cdp,
    allowed: AllowList,
}

impl UserBrowser {
    /// Connects to the browser at `address`, a loopback DevTools address.
    /// The browser may ask the user to allow the connection first.
    pub async fn connect(address: &str) -> Result<Self, String> {
        if !is_loopback(address) {
            return Err("only a browser on this machine can be used".into());
        }
        let root = tokio::time::timeout(Duration::from_secs(60), Cdp::connect(address))
            .await
            .map_err(|_| "the browser did not accept the connection".to_string())??;
        Ok(Self {
            root,
            allowed: AllowList::default(),
        })
    }

    /// The tabs this connection opened and may still use.
    pub fn allowed(&self) -> &AllowList {
        &self.allowed
    }

    /// Opens a blank tab and puts it on the allow-list.
    pub async fn new_tab(&self) -> Result<String, String> {
        let created = self
            .root
            .call("Target.createTarget", json!({ "url": "about:blank" }))
            .await?;
        let target = created["targetId"]
            .as_str()
            .ok_or("the browser did not open a tab")?;
        self.allowed.add(target);
        Ok(target.to_string())
    }

    /// Attaches to a tab this connection opened, returning its session id
    /// and a connection that only reaches that tab. Any other tab is
    /// refused without asking the browser.
    pub async fn attach(&self, target: &str) -> Result<(String, Cdp), String> {
        self.check(target)?;
        let attached = self
            .root
            .call(
                "Target.attachToTarget",
                json!({ "targetId": target, "flatten": true }),
            )
            .await?;
        let session = attached["sessionId"]
            .as_str()
            .ok_or("the browser did not attach to the tab")?
            .to_string();
        let tab = self.tab(target, &session);
        Ok((session, tab))
    }

    /// Closes a tab this connection opened.
    pub async fn close_tab(&self, target: &str) -> Result<(), String> {
        self.check(target)?;
        self.root
            .call("Target.closeTarget", json!({ "targetId": target }))
            .await?;
        self.allowed.remove(target);
        Ok(())
    }

    fn check(&self, target: &str) -> Result<(), String> {
        if self.allowed.allows(target) {
            Ok(())
        } else {
            Err("the agent can only use tabs it opened".into())
        }
    }

    fn tab(&self, target: &str, session: &str) -> Cdp {
        self.root
            .bind(session, tab_gate(self.allowed.clone(), target.to_string()))
    }
}

/// The agent's hold on one tab of the user's browser. Dropping it (the
/// tool closing the browser, the setting turned off, the session closed)
/// removes the banner and detaches, leaving the tab to the user.
pub struct Lease {
    browser: UserBrowser,
    tab: Cdp,
    target: String,
    session: String,
    banner: Option<String>,
}

impl Lease {
    /// The tab's target id.
    pub fn target(&self) -> &str {
        &self.target
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(identifier) = self.banner.take() {
            self.tab.notify(
                "Page.removeScriptToEvaluateOnNewDocument",
                json!({ "identifier": identifier }),
            );
        }
        self.tab.notify(
            "Runtime.evaluate",
            json!({ "expression": remove_banner_script() }),
        );
        self.browser.root.notify(
            "Target.detachFromTarget",
            json!({ "sessionId": self.session }),
        );
        self.browser.allowed.remove(&self.target);
    }
}

impl Browser {
    /// Opens a new tab in the user's browser at `address`, shows the
    /// banner in it, and drives it like the agent's own page. Call only
    /// after the user approved the tab.
    pub async fn open_user_tab(address: &str) -> Result<Self, String> {
        let browser = UserBrowser::connect(address).await?;
        let target = browser.new_tab().await?;
        let (session, cdp) = match browser.attach(&target).await {
            Ok(attached) => attached,
            Err(err) => {
                let _ = browser.close_tab(&target).await;
                return Err(err);
            }
        };
        let tab = browser.tab(&target, &session);
        let mut lease = Lease {
            browser,
            tab,
            target: target.clone(),
            session,
            banner: None,
        };
        let banner = banner_script();
        let ready = async {
            cdp.call("Page.enable", json!({})).await?;
            cdp.call("Accessibility.enable", json!({})).await?;
            let added: Value = cdp
                .call(
                    "Page.addScriptToEvaluateOnNewDocument",
                    json!({ "source": banner }),
                )
                .await?;
            lease.banner = added["identifier"].as_str().map(str::to_string);
            cdp.call("Runtime.evaluate", json!({ "expression": banner }))
                .await?;
            Ok::<(), String>(())
        }
        .await;
        if let Err(err) = ready {
            let _ = lease.browser.close_tab(&target).await;
            return Err(err);
        }
        Ok(Self {
            cdp: Arc::new(cdp),
            backend: BrowserBackend::UserTab(lease),
            controls: vec![],
            generation: 0,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_address_from_a_devtools_active_port_file() {
        assert_eq!(
            parse_active_port("9222\n/devtools/browser/abc-123\n"),
            Some("ws://127.0.0.1:9222/devtools/browser/abc-123".into())
        );
        assert_eq!(parse_active_port(""), None);
        assert_eq!(parse_active_port("9222\n"), None);
        assert_eq!(parse_active_port("x\n/devtools/browser/a"), None);
        assert_eq!(parse_active_port("9222\n/devtools/page/a"), None);
    }

    #[test]
    fn finds_a_browser_in_a_profile_folder_that_allows_debugging() {
        let root = std::env::temp_dir().join(format!("ig-usertab-{}", std::process::id()));
        let (off, on) = (root.join("off"), root.join("on"));
        std::fs::create_dir_all(&off).unwrap();
        std::fs::create_dir_all(&on).unwrap();
        std::fs::write(on.join("DevToolsActivePort"), "4100\n/devtools/browser/x").unwrap();
        let found = Locator::Profiles(vec![root.join("missing"), off, on]).addresses();
        assert_eq!(
            found,
            vec!["ws://127.0.0.1:4100/devtools/browser/x".to_string()]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_tab_connection_refuses_methods_that_reach_past_the_tab() {
        let allowed = AllowList::default();
        allowed.add("mine");
        let gate = tab_gate(allowed.clone(), "mine".into());
        assert!(gate("Accessibility.getFullAXTree").is_ok());
        for method in [
            "Target.getTargets",
            "Target.attachToTarget",
            "Target.setDiscoverTargets",
            "Network.getAllCookies",
            "Storage.getCookies",
            "Browser.close",
        ] {
            assert!(gate(method).is_err(), "{method} must be refused");
        }
        allowed.remove("mine");
        assert!(gate("Accessibility.getFullAXTree").is_err());
    }

    #[tokio::test]
    async fn only_a_browser_on_this_machine_is_connected_to() {
        let err = UserBrowser::connect("ws://example.com:9222/devtools/browser/x")
            .await
            .err()
            .unwrap();
        assert!(err.contains("this machine"), "{err}");
    }
}
