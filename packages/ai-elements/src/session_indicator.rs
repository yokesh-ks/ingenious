// SPDX-License-Identifier: Apache-2.0
//! A session's DotMatrix (PRD 2.0 §19.2): waiting while a card needs the
//! user, working while the agent works, offline without a connection, and
//! nothing for an idle session.

use dioxus::prelude::*;

use crate::dot_matrix::{DotMatrix, DotMatrixState};
use crate::i18n::t;

/// What a session is doing, as far as its indicator needs to know.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SessionActivity {
    pub running: bool,
    /// An approval card or question waits for the user's answer.
    pub awaiting_approval: bool,
    /// `false` while the live connection to the host is down.
    pub connected: bool,
}

impl SessionActivity {
    /// The indicator's state, or `None` for an idle session.
    pub fn state(self) -> Option<DotMatrixState> {
        if !self.connected {
            return Some(DotMatrixState::Offline);
        }
        if !self.running {
            return None;
        }
        Some(if self.awaiting_approval {
            DotMatrixState::Waiting
        } else {
            DotMatrixState::Thinking
        })
    }
}

/// The indicator for a session row or header; nothing while it is idle.
#[component]
pub fn SessionIndicator(
    activity: SessionActivity,
    #[props(into, default)] class: Option<String>,
) -> Element {
    let Some(state) = activity.state() else {
        return rsx! {};
    };
    let label = t(match state {
        DotMatrixState::Offline => "session.sessionIndicator.offline",
        DotMatrixState::Waiting => "session.sessionIndicator.waiting",
        _ => "session.sessionIndicator.thinking",
    });
    rsx! {
        DotMatrix { state, label, class: class.unwrap_or_else(|| "size-3".into()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_indicator_follows_the_session() {
        let idle = SessionActivity {
            connected: true,
            ..Default::default()
        };
        assert_eq!(idle.state(), None);
        let working = SessionActivity {
            running: true,
            ..idle
        };
        assert_eq!(working.state(), Some(DotMatrixState::Thinking));
        let waiting = SessionActivity {
            awaiting_approval: true,
            ..working
        };
        assert_eq!(waiting.state(), Some(DotMatrixState::Waiting));
        let offline = SessionActivity {
            connected: false,
            ..waiting
        };
        assert_eq!(offline.state(), Some(DotMatrixState::Offline));
    }
}
