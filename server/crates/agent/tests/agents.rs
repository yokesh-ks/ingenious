//! Agents a project defines (PRD §6.2 Plugin architecture): Markdown files
//! in `.agents/agents/` with a name, a description, the tools they may use
//! and their instructions.

use std::{fs, path::PathBuf};

use agent::agents::{self, AgentDef};

fn project(files: &[(&str, &str)]) -> PathBuf {
    use std::sync::atomic::{AtomicUsize, Ordering};
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-agent-defs-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    for (name, body) in files {
        let path = dir.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, body).unwrap();
    }
    dir
}

const REVIEWER: &str = "---\nname: reviewer\ndescription: Reviews changes without editing\n\
                        tools: read, glob, grep\n---\n\nReview the change.\nReport by priority.\n";

#[test]
fn an_agent_file_gives_its_name_description_tools_and_instructions() {
    let agent = agents::parse(".agents/agents/reviewer.md", REVIEWER).unwrap();
    assert_eq!(
        agent,
        AgentDef {
            name: "reviewer".into(),
            description: "Reviews changes without editing".into(),
            tools: Some(vec!["read".into(), "glob".into(), "grep".into()]),
            instructions: "Review the change.\nReport by priority.".into(),
            path: ".agents/agents/reviewer.md".into(),
        }
    );
}

#[test]
fn tools_can_be_a_bracketed_or_block_list_or_left_out() {
    let path = ".agents/agents/a.md";
    let flow = agents::parse(
        path,
        "---\nname: a\ndescription: d\ntools: [read, \"bash\", read]\n---\nGo.\n",
    )
    .unwrap();
    assert_eq!(flow.tools, Some(vec!["read".into(), "bash".into()]));

    let block = agents::parse(
        path,
        "---\nname: a\ntools:\n  - read\n  - 'web_fetch'\ndescription: d\n---\nGo.\n",
    )
    .unwrap();
    assert_eq!(block.tools, Some(vec!["read".into(), "web_fetch".into()]));
    assert_eq!(block.description, "d");

    let none = agents::parse(path, "---\nname: a\ndescription: d\n---\nGo.\n").unwrap();
    assert_eq!(none.tools, None, "no tools line means every tool");

    let empty = agents::parse(path, "---\nname: a\ndescription: d\ntools: []\n---\nGo.\n").unwrap();
    assert_eq!(empty.tools, Some(vec![]));
}

#[test]
fn a_broken_agent_file_says_what_is_wrong() {
    let path = ".agents/agents/a.md";
    let cases = [
        (
            "Just text.\n",
            "the file has no frontmatter between --- lines",
        ),
        (
            "---\ndescription: d\n---\nGo.\n",
            "the frontmatter has no name",
        ),
        (
            "---\nname: a\n---\nGo.\n",
            "the frontmatter has no description",
        ),
        (
            "---\nname: b\ndescription: d\n---\nGo.\n",
            "the name b does not match the file name; name the file b.md",
        ),
        (
            "---\nname: a\ndescription: d\n---\n\n",
            "the file has no instructions after its frontmatter",
        ),
        (
            "---\nname: a\ndescription: d\ntools: read, rm -rf\n---\nGo.\n",
            "\"rm -rf\" in tools is not a tool name",
        ),
    ];
    for (text, error) in cases {
        assert_eq!(agents::parse(path, text).unwrap_err(), error, "{text}");
    }
    assert!(agents::parse(
        ".agents/agents/Bad.md",
        "---\nname: Bad\ndescription: d\n---\nGo.\n"
    )
    .unwrap_err()
    .contains("must be lowercase"));
}

#[test]
fn scanning_a_project_lists_its_agents_and_reports_broken_files() {
    let dir = project(&[
        (".agents/agents/reviewer.md", REVIEWER),
        (
            ".agents/agents/docs.md",
            "---\nname: docs\ndescription: Writes docs\n---\nWrite docs.\n",
        ),
        (".agents/agents/broken.md", "---\nname: broken\n---\nGo.\n"),
        (".agents/agents/notes.txt", "not an agent"),
        (
            ".agents/agents/nested/inner.md",
            "---\nname: inner\ndescription: d\n---\nGo.\n",
        ),
    ]);
    let scan = agents::scan(&dir);
    let names: Vec<&str> = scan.agents.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["docs", "reviewer"]);
    assert_eq!(
        scan.problems,
        vec![(
            ".agents/agents/broken.md".to_string(),
            "the frontmatter has no description".to_string()
        )]
    );

    assert_eq!(agents::find(&dir, "reviewer").unwrap().name, "reviewer");
    assert_eq!(
        agents::find(&dir, "broken").unwrap_err(),
        "The broken agent in .agents/agents/broken.md is broken: the frontmatter has no \
         description"
    );
    assert_eq!(
        agents::find(&dir, "ghost").unwrap_err(),
        "This project has no agent named ghost."
    );
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn a_project_without_an_agents_folder_has_no_agents() {
    let dir = project(&[]);
    assert_eq!(agents::scan(&dir), agents::Scan::default());
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn an_agent_naming_a_missing_tool_is_refused_with_its_names() {
    let agent = agents::parse(
        ".agents/agents/a.md",
        "---\nname: a\ndescription: d\ntools: read, mcp__db__query, bash, jira\n---\nGo.\n",
    )
    .unwrap();
    let available = ["read", "bash", "grep"];
    assert_eq!(agent.missing_tools(&available), ["mcp__db__query", "jira"]);
    assert_eq!(
        agent.refusal(&available).unwrap(),
        "The a agent cannot run in this session: it names the tools mcp__db__query, jira, \
         which this session does not have. Remove them from .agents/agents/a.md, or connect \
         what provides them, then choose the agent again."
    );
    assert_eq!(
        agent.refusal(&["read", "bash", "mcp__db__query", "jira"]),
        None
    );
}

#[test]
fn the_agent_prompt_holds_its_instructions() {
    let agent = agents::parse(".agents/agents/reviewer.md", REVIEWER).unwrap();
    let prompt = agent.system_prompt();
    assert!(prompt.contains("project's reviewer agent, defined in .agents/agents/reviewer.md"));
    assert!(prompt.contains(
        "<agent name=\"reviewer\" path=\".agents/agents/reviewer.md\">\nReview the change.\n\
         Report by priority.\n</agent>"
    ));
}

#[test]
fn a_session_acting_as_an_agent_is_offered_only_its_tools() {
    use agent::tools::ToolBox;

    let dir = project(&[]);
    let all = ToolBox::new(&dir);
    let reviewer = all.with_agent(Some("reviewer"), Some(vec!["read".into(), "grep".into()]));
    let names: Vec<&str> = reviewer.specs().iter().map(|s| s.name).collect();
    assert_eq!(names, ["read", "grep"]);
    assert_eq!(reviewer.agent(), Some("reviewer"));
    assert!(!reviewer.allows("write"));
    assert_eq!(
        reviewer.refusal("write"),
        "write is not available: the reviewer agent this session acts as may not use it. \
         Use the tools you were given."
    );
    // A read-only turn keeps the agent's limits.
    let read_only: Vec<&str> = reviewer
        .read_only()
        .specs()
        .iter()
        .map(|s| s.name)
        .collect();
    assert_eq!(read_only, ["read", "grep"]);

    // An agent that names no tools keeps every tool; the default agent too.
    let open = all.with_agent(Some("helper"), None);
    assert_eq!(open.specs().len(), all.specs().len());
    assert_eq!(
        all.with_agent(None, Some(vec!["read".into()])).agent(),
        None
    );
    assert_eq!(
        all.with_agent(None, Some(vec!["read".into()]))
            .specs()
            .len(),
        all.specs().len()
    );
    fs::remove_dir_all(dir).unwrap();
}
