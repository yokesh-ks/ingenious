//! Agents a project defines (PRD §6.2 Plugin architecture).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// An agent defined in a project's `.agents/agents/` folder: its own
/// instructions and the tools it may use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectAgent {
    pub name: String,
    pub description: String,
    /// The tools the agent may use, by name; `None` lets it use every
    /// tool the session has.
    pub tools: Option<Vec<String>>,
    /// The agent's file, relative to the project folder.
    pub path: String,
}

/// An agent file that could not be read as an agent, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct AgentProblem {
    /// The file, relative to the project folder.
    pub path: String,
    pub error: String,
}

/// `GET /api/projects/{id}/agents`: the project's agents by name, and the
/// files that are broken.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct ProjectAgents {
    pub agents: Vec<ProjectAgent>,
    pub problems: Vec<AgentProblem>,
}

/// Body of `PUT /api/sessions/{id}/agent`: the project agent the session
/// acts as from its next request, by name, or `None` for the default agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SetSessionAgentRequest {
    pub agent: Option<String>,
}
