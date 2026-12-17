//! Installed packages and the permissions they ask for (PRD 2.0 §4.1,
//! §5 Policy, §15 Settings → Extensions).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The user's answer to one permission a package asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
pub enum GrantState {
    /// Not answered yet: the package waits for the user.
    Asked,
    Granted,
    Denied,
}

/// One permission a package asks for, with the user's answer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackagePermission {
    /// Such as `network` or `fs.read`.
    pub name: String,
    pub state: GrantState,
}

/// An installed package. It loads, and its capabilities are registered,
/// only when it is switched on and every permission it asks for is
/// granted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct InstalledPackage {
    pub id: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub capabilities: Vec<String>,
    pub permissions: Vec<PackagePermission>,
    /// The user has not switched it off.
    pub enabled: bool,
    /// Switched on with every permission granted, so its capabilities are
    /// registered.
    pub loaded: bool,
}

/// The installed packages, by id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PackageList {
    pub packages: Vec<InstalledPackage>,
}

/// The user's answer to one permission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct GrantRequest {
    pub granted: bool,
}

/// Switches a package on or off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnableRequest {
    pub enabled: bool,
}
