//! Pairing another device with this host (PRD 2.0 §15 Settings → Pairing,
//! §5).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a paired device may do on this host (PRD 2.0 §15 Settings → Remote
/// Control, §17). Every one is off for a new device.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum RemoteCapability {
    /// Read and send chat messages, and follow sessions as they run.
    Chat,
    /// See projects, changes, schedules and previews.
    WorkbenchView,
    /// Act on the workbench: commit, push, run and change things.
    WorkbenchControl,
    /// Open and type in terminals.
    Terminal,
    /// Read, write and search files.
    FileOperations,
    /// Answer approvals that bots and agents ask for.
    BotApprovals,
    /// See usage and costs.
    Usage,
}

impl RemoteCapability {
    /// Every capability, in the order Settings lists them.
    pub const ALL: [RemoteCapability; 7] = [
        RemoteCapability::Chat,
        RemoteCapability::WorkbenchView,
        RemoteCapability::WorkbenchControl,
        RemoteCapability::Terminal,
        RemoteCapability::FileOperations,
        RemoteCapability::BotApprovals,
        RemoteCapability::Usage,
    ];

    /// The name stored and sent on the wire, such as `workbench_view`.
    pub fn name(self) -> &'static str {
        match self {
            RemoteCapability::Chat => "chat",
            RemoteCapability::WorkbenchView => "workbench_view",
            RemoteCapability::WorkbenchControl => "workbench_control",
            RemoteCapability::Terminal => "terminal",
            RemoteCapability::FileOperations => "file_operations",
            RemoteCapability::BotApprovals => "bot_approvals",
            RemoteCapability::Usage => "usage",
        }
    }

    /// The capability called `name`, if this build knows it.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }
}

/// Who can reach the host over the network.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum NetworkAccess {
    /// Only this machine: the host listens on 127.0.0.1.
    Loopback,
    /// Other devices on the local network can reach it too. Every request
    /// from them needs a paired device's token.
    Lan,
}

/// The pairing page: the link another device opens to pair, when it stops
/// working, and how the host can be reached.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PairingStatus {
    /// The address another device opens to pair; it carries a one-time
    /// code.
    pub link: String,
    /// When the code in `link` stops working, in milliseconds since the
    /// Unix epoch.
    pub expires_at: i64,
    pub network: NetworkAccess,
    /// The addresses the host listens on, such as `http://127.0.0.1:3000`.
    pub addresses: Vec<String>,
    /// How many devices are paired and not revoked.
    pub devices: u32,
}

/// Switches who can reach the host.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct NetworkRequest {
    pub network: NetworkAccess,
}

/// A device pairing with the code from the pairing link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PairRequest {
    pub code: String,
    /// What the user calls the device, such as `Ana's phone`.
    pub name: String,
    /// The kind of device, such as `android`, `web` or `extension`.
    #[serde(default)]
    #[ts(optional)]
    pub platform: Option<String>,
}

/// A newly paired device: its id and the token it sends with every request
/// as `Authorization: Bearer <token>`. The token is shown only once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PairedDevice {
    pub device_id: String,
    pub token: String,
}

/// One paired device in Settings → Pairing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
    /// The kind of device; empty when it did not say.
    pub platform: String,
    /// When it paired, in milliseconds since the Unix epoch.
    pub created_at: i64,
    /// When it last reached the host, if ever.
    pub last_seen: Option<i64>,
    /// When it was revoked; a revoked device's token no longer works.
    pub revoked_at: Option<i64>,
}

/// Every paired device, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DeviceList {
    pub devices: Vec<DeviceInfo>,
}

/// A new name for a paired device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct RenameDevice {
    pub name: String,
}
