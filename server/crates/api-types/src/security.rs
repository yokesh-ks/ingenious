//! Security Hub (PRD 2.0 §13): scans, the findings and threats they raise,
//! and the Overview's counts (#545).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Open findings or threats by severity.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SeverityCounts {
    pub critical: i64,
    pub high: i64,
    pub medium: i64,
    pub low: i64,
    pub info: i64,
}

impl SeverityCounts {
    pub fn total(&self) -> i64 {
        self.critical + self.high + self.medium + self.low + self.info
    }
}

/// `GET /api/security/overview`: what the Security Hub's Overview shows.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SecurityOverview {
    /// Open findings.
    pub findings: SeverityCounts,
    /// Open threats.
    pub threats: SeverityCounts,
    /// Scans run so far.
    pub scans: i64,
    /// Scans queued or running.
    pub running: i64,
    /// When the latest scan started, in milliseconds.
    pub last_scan_at: Option<i64>,
}
