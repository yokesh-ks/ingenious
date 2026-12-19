//! The Daily Digest template (PRD 2.0 §10): a daily task that sums up the
//! commits in each project since the last digest, with sections for
//! completed work items, usage spend and open findings once those features
//! have data, in one note delivered with the task's prompt.

use std::path::Path;

use api_types::{ScheduleRule, ScheduleTarget, ScheduleTemplate};
use sqlx::SqlitePool;

use crate::projects;

/// The Daily Digest template's id.
pub const DAILY_DIGEST: &str = "daily_digest";

/// How far back the first digest looks: one day.
pub const FIRST_DIGEST_SPAN_MS: i64 = 24 * 3_600_000;

/// The most commits listed for one project.
const COMMITS_PER_PROJECT: usize = 50;

/// Every template a task can be made from.
pub fn templates() -> Vec<ScheduleTemplate> {
    vec![ScheduleTemplate {
        id: DAILY_DIGEST.to_owned(),
        name: "Daily Digest".to_owned(),
        description: "Every evening, one note on the commits, finished work, spend and open \
                      findings since the last digest."
            .to_owned(),
        prompt: "Write my daily digest from the notes above: a few lines on what moved in \
                 each project, then anything that needs my attention tomorrow."
            .to_owned(),
        rule: ScheduleRule::Daily {
            hour: 18,
            minute: 0,
        },
        target: ScheduleTarget::NewOnce,
    }]
}

/// The template `id`, if there is one.
pub fn template(id: &str) -> Option<ScheduleTemplate> {
    templates().into_iter().find(|t| t.id == id)
}

/// One project's commits since the last digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCommits {
    pub project: String,
    /// `<short id> <subject>`, newest first.
    pub commits: Vec<String>,
}

/// What a digest reports. A section that is `None` comes from a feature
/// with nothing to report yet, and is left out of the note.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Digest {
    /// Milliseconds since the Unix epoch the digest counts from.
    pub since: i64,
    pub commits: Vec<ProjectCommits>,
    pub work_items: Option<Vec<String>>,
    pub usage: Option<String>,
    pub findings: Option<Vec<String>>,
}

/// Gathers the digest since `since`: the commits in every project whose
/// folder is a git repository. Projects with no new commits are left out.
pub async fn gather(pool: &SqlitePool, since: i64) -> Digest {
    let projects = projects::all_projects(pool).await.unwrap_or_default();
    let folders: Vec<(String, String)> = projects
        .into_iter()
        .filter(|p| !p.missing)
        .map(|p| (p.name, p.path))
        .collect();
    let commits = tokio::task::spawn_blocking(move || {
        folders
            .into_iter()
            .filter_map(|(project, path)| {
                let commits = project_commits(Path::new(&path), since)?;
                Some(ProjectCommits { project, commits })
            })
            .collect()
    })
    .await
    .unwrap_or_default();
    Digest {
        since,
        commits,
        ..Digest::default()
    }
}

/// A folder's commits since `since`, or `None` when it has none or is not
/// a git repository.
fn project_commits(dir: &Path, since: i64) -> Option<Vec<String>> {
    if !git::is_repository(dir) {
        return None;
    }
    let commits = git::commits_since(dir, since, COMMITS_PER_PROJECT).ok()?;
    (!commits.is_empty()).then_some(commits)
}

/// `at` (milliseconds since the Unix epoch) as a local date and time in
/// `tz`, such as `2027-01-04 18:00`.
pub fn local_time(at: i64, tz: &jiff::tz::TimeZone) -> String {
    let at = jiff::Timestamp::from_millisecond(at).unwrap_or_default();
    tz.to_datetime(at).strftime("%Y-%m-%d %H:%M").to_string()
}

/// The digest as a Markdown note. `since` is written as the time it
/// counts from, already in the user's words.
pub fn note(digest: &Digest, since: &str) -> String {
    let mut out = format!("# Daily digest\n\nSince {since}.\n\n## Commits\n\n");
    if digest.commits.is_empty() {
        out.push_str("No new commits.\n");
    }
    for project in &digest.commits {
        out.push_str(&format!("### {}\n\n", project.project));
        for commit in &project.commits {
            out.push_str(&format!("- {commit}\n"));
        }
        out.push('\n');
    }
    if let Some(items) = &digest.work_items {
        out.push_str("\n## Work items completed\n\n");
        for item in items {
            out.push_str(&format!("- {item}\n"));
        }
    }
    if let Some(usage) = &digest.usage {
        out.push_str(&format!("\n## Usage\n\n{usage}\n"));
    }
    if let Some(findings) = &digest.findings {
        out.push_str("\n## Open findings\n\n");
        for finding in findings {
            out.push_str(&format!("- {finding}\n"));
        }
    }
    out.trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_daily_digest_runs_daily_into_one_session() {
        let digest = template(DAILY_DIGEST).unwrap();
        assert!(matches!(digest.rule, ScheduleRule::Daily { .. }));
        assert_eq!(digest.target, ScheduleTarget::NewOnce);
        assert!(template("nope").is_none());
    }

    #[test]
    fn a_note_lists_each_projects_commits_and_only_sections_with_data() {
        let mut digest = Digest {
            since: 0,
            commits: vec![ProjectCommits {
                project: "ingenious".into(),
                commits: vec!["abc1234 Add the digest".into()],
            }],
            ..Digest::default()
        };
        let plain = note(&digest, "yesterday");
        assert!(plain.contains("### ingenious\n\n- abc1234 Add the digest"));
        for missing in ["Work items", "Usage", "Open findings"] {
            assert!(!plain.contains(missing), "{missing}");
        }
        digest.work_items = Some(vec!["Ship the digest".into()]);
        digest.usage = Some("$1.20 across 3 sessions".into());
        digest.findings = Some(vec!["A token in a log".into()]);
        let full = note(&digest, "yesterday");
        assert!(full.contains("## Work items completed\n\n- Ship the digest"));
        assert!(full.contains("## Usage\n\n$1.20 across 3 sessions"));
        assert!(full.contains("## Open findings\n\n- A token in a log"));
        assert!(note(&Digest::default(), "yesterday").contains("No new commits."));
        assert_eq!(local_time(0, &jiff::tz::TimeZone::UTC), "1970-01-01 00:00");
    }

    #[test]
    fn commits_are_read_since_a_time() {
        let dir = std::env::temp_dir().join(format!("digest-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        git::init(&dir).unwrap();
        let run = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .current_dir(&dir)
                .status()
                .unwrap()
                .success();
            assert!(ok, "{args:?}");
        };
        run(&["commit", "--allow-empty", "-m", "First"]);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        let found = project_commits(&dir, now - 3_600_000).unwrap();
        assert_eq!(found.len(), 1);
        assert!(found[0].ends_with(" First"), "{found:?}");
        assert_eq!(project_commits(&dir, now + 3_600_000), None);
        assert_eq!(project_commits(&std::env::temp_dir(), 0), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
