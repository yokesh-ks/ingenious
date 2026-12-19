//! Read-only viewers in the workbench (PRD 2.0 §8.4, #512): `.env` files
//! with their values masked, SQLite and Postgres tables, and the running
//! containers.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// What a session's folder holds that the viewers can open.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct InspectTargets {
    /// `.env` files, as `/`-separated paths in the folder.
    pub env_files: Vec<String>,
    /// SQLite databases (`.db`, `.sqlite`, `.sqlite3`), likewise.
    pub sqlite_files: Vec<String>,
}

/// One variable in a `.env` file, its value hidden.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvEntry {
    pub key: String,
    /// How many characters the value has.
    pub length: u32,
}

/// A `.env` file's variables, in file order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvFile {
    pub path: String,
    pub entries: Vec<EnvEntry>,
}

/// One value, shown because the user asked to reveal it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct EnvValue {
    pub key: String,
    pub value: String,
}

/// A table or view in a database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DbTable {
    /// The name to ask for its rows by; `schema.table` for Postgres.
    pub name: String,
    /// True for a view.
    pub view: bool,
}

/// A page of a table's rows, every value as text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DbRows {
    pub table: String,
    pub columns: Vec<String>,
    /// `null` for a SQL NULL.
    pub rows: Vec<Vec<Option<String>>>,
    /// The first row's place in the table, from 0.
    pub offset: u32,
    /// True when the table has rows after this page.
    pub more: bool,
}

/// A Postgres database to read, by its connection URL.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PostgresRequest {
    pub url: String,
    /// The table to read rows of; none to list the tables.
    #[serde(default)]
    #[ts(optional)]
    pub table: Option<String>,
    #[serde(default)]
    pub offset: u32,
}

/// One running container.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ContainerInfo {
    pub id: String,
    pub name: String,
    pub image: String,
    /// Docker's own words, like "Up 2 hours".
    pub status: String,
    pub ports: String,
}

/// The running containers, or why they can't be listed.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct ContainerStatus {
    /// False when Docker isn't installed or isn't running.
    pub available: bool,
    pub containers: Vec<ContainerInfo>,
    /// What Docker said when it couldn't list them.
    #[serde(default)]
    #[ts(optional)]
    pub problem: Option<String>,
}
