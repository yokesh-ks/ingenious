//! Turns a Chrome accessibility tree (`Accessibility.getFullAXTree`) into
//! the text the model reads: headings as `## …`, text runs, and controls
//! as `[n] role "name" (states)`. The numbers map to DOM nodes.

use std::collections::HashMap;

use serde_json::Value;

/// Roles that become numbered controls.
const CONTROLS: &[&str] = &[
    "button",
    "link",
    "textbox",
    "searchbox",
    "combobox",
    "checkbox",
    "radio",
    "switch",
    "tab",
    "menuitem",
    "option",
    "slider",
    "spinbutton",
    "textarea",
];
const STATES: &[&str] = &[
    "checked", "selected", "expanded", "disabled", "required", "pressed", "invalid",
];
pub const MAX_CHARS: usize = 20_000;

pub struct PageState {
    pub text: String,
    /// `controls[n - 1]` is the `backendDOMNodeId` of control `[n]`.
    pub controls: Vec<i64>,
}

fn value_of(v: &Value) -> Option<&str> {
    v["value"].as_str().filter(|s| !s.trim().is_empty())
}

pub fn render(nodes: &[Value]) -> PageState {
    let by_id: HashMap<&str, &Value> = nodes
        .iter()
        .filter_map(|n| Some((n["nodeId"].as_str()?, n)))
        .collect();
    let mut out = PageState {
        text: String::new(),
        controls: vec![],
    };
    if let Some(root) = nodes.iter().find(|n| n.get("parentId").is_none()) {
        walk(root, &by_id, &mut out);
    }
    if out.text.chars().count() > MAX_CHARS {
        out.text = out.text.chars().take(MAX_CHARS).collect::<String>() + "\n… (page truncated)";
    }
    out
}

fn walk(node: &Value, by_id: &HashMap<&str, &Value>, out: &mut PageState) {
    let role = value_of(&node["role"]).unwrap_or("");
    let name = value_of(&node["name"]).unwrap_or("").trim();
    let ignored = node["ignored"].as_bool().unwrap_or(false);
    let mut descend = true;
    if !ignored {
        if role == "heading" && !name.is_empty() {
            out.text.push_str(&format!("## {name}\n"));
            descend = false;
        } else if role == "StaticText" && !name.is_empty() {
            out.text.push_str(name);
            out.text.push('\n');
        } else if CONTROLS.contains(&role) {
            if let Some(backend) = node["backendDOMNodeId"].as_i64() {
                out.controls.push(backend);
                let states: Vec<String> = node["properties"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|p| p["name"].as_str().is_some_and(|n| STATES.contains(&n)))
                    .filter(|p| p["value"]["value"].as_bool() != Some(false))
                    .filter_map(|p| {
                        let n = p["name"].as_str()?;
                        let v = &p["value"]["value"];
                        Some(match v.as_str() {
                            Some(s) if s != "true" => format!("{n}={s}"),
                            _ => n.to_string(),
                        })
                    })
                    .collect();
                out.text
                    .push_str(&format!("[{}] {role} \"{name}\"", out.controls.len()));
                if !states.is_empty() {
                    out.text.push_str(&format!(" ({})", states.join(", ")));
                }
                out.text.push('\n');
            }
            descend = false;
        }
    }
    if descend {
        for child in node["childIds"].as_array().into_iter().flatten() {
            if let Some(child) = child.as_str().and_then(|id| by_id.get(id)) {
                walk(child, by_id, out);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> Vec<Value> {
        serde_json::from_str(include_str!("fixtures/ax_tree.json")).unwrap()
    }

    #[test]
    fn renders_headings_text_and_numbered_controls_in_page_order() {
        let state = render(&fixture());
        assert_eq!(
            state.text,
            "## Docs\nWelcome to the docs.\n[1] link \"Install\"\n[2] textbox \"Search\"\n[3] checkbox \"Remember me\" (checked)\n[4] button \"Go\" (disabled)\n"
        );
        assert_eq!(state.controls, vec![11, 12, 13, 14]);
    }

    #[test]
    fn ignored_nodes_are_skipped_but_their_children_are_walked() {
        let state = render(&fixture());
        assert!(!state.text.contains("hidden"));
        assert!(state.text.contains("Install"));
    }

    #[test]
    fn long_pages_are_truncated() {
        let mut nodes = vec![serde_json::json!({
            "nodeId": "1", "role": {"value": "RootWebArea"}, "childIds": ["2"]
        })];
        nodes.push(serde_json::json!({
            "nodeId": "2", "parentId": "1", "role": {"value": "StaticText"},
            "name": {"value": "x".repeat(MAX_CHARS + 10)}
        }));
        let state = render(&nodes);
        assert!(state.text.ends_with("… (page truncated)"));
    }
}
