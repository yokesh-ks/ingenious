//! Customers that work items can be linked to (PRD 2.0 §8.1, #495).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A customer: a contact the work is for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Customer {
    pub id: String,
    pub name: String,
    pub email: String,
    pub company: String,
    pub notes: String,
    /// How many work items are linked to them.
    pub item_count: u32,
    pub created_at: i64,
    pub updated_at: i64,
}

/// Body of `POST /api/customers` and `PUT /api/customers/{id}`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize, TS)]
pub struct SaveCustomerRequest {
    pub name: String,
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub company: String,
    #[serde(default)]
    pub notes: String,
}

/// Body of `POST /api/work-items/{id}/customers`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LinkCustomerRequest {
    pub customer_id: String,
}
