//! Git operations for the session's git actions (PRD §6.2 Git actions).
//! They run the `git` command-line tool in the project folder, so they see
//! exactly what the user's own git sees.

use std::{path::Path, process::Command};

pub use api_types::{CommitResult, GitStatus, PushResult, WorkingChange};

/// Runs `git args…` in `dir` and returns its stdout, or its stderr as the
/// error.
fn git(dir: &Path, args: &[&str]) -> Result<Vec<u8>, String> {
    git_with(dir, args, &[])
}

/// `git` with extra environment variables.
fn git_with(dir: &Path, args: &[&str], env: &[(String, String)]) -> Result<Vec<u8>, String> {
    let out = Command::new("git")
        .args(args)
        .envs(env.iter().map(|(k, v)| (k.as_str(), v.as_str())))
        .current_dir(dir)
        // Never wait for a password prompt nobody can answer.
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

/// The current branch (or short commit when detached) and how many files
/// have staged and unstaged changes, new files counting as unstaged.
pub fn status(dir: &Path) -> Result<GitStatus, String> {
    let out = git(dir, &["status", "--porcelain=v2", "--branch", "-z"])?;
    let mut head = None;
    let mut oid = None;
    let (mut staged, mut changed) = (0, 0);
    let mut records = out.split(|b| *b == 0).filter(|r| !r.is_empty());
    while let Some(record) = records.next() {
        let line = String::from_utf8_lossy(record);
        if let Some(name) = line.strip_prefix("# branch.head ") {
            head = Some(name.to_string());
        } else if let Some(sha) = line.strip_prefix("# branch.oid ") {
            oid = Some(sha.to_string());
        } else if line.starts_with("? ") {
            changed += 1;
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            let xy = line.get(2..4).unwrap_or("..");
            let (x, y) = (&xy[..1], &xy[1..]);
            if line.starts_with("u ") {
                changed += 1;
            } else {
                if x != "." {
                    staged += 1;
                }
                if y != "." {
                    changed += 1;
                }
            }
            // A rename or copy is followed by its original path.
            if line.starts_with("2 ") {
                records.next();
            }
        }
    }
    let detached = head.as_deref() == Some("(detached)");
    let branch = if detached {
        oid.map(|sha| sha.chars().take(7).collect())
    } else {
        head
    };
    Ok(GitStatus {
        branch,
        detached,
        staged,
        changed,
    })
}

/// Creates branch `name` from the current commit and checks it out.
/// Most files listed by [`changes`].
const MAX_CHANGES: usize = 500;

/// Longest diff [`changes`] returns for one file; a longer one is left out.
const MAX_DIFF_BYTES: usize = 256 * 1024;

/// Every file with uncommitted changes and its diff against the last commit
/// (Issue #627). New files are listed one by one, not by folder.
pub fn changes(dir: &Path) -> Result<Vec<WorkingChange>, String> {
    let out = git(
        dir,
        &["status", "--porcelain=v2", "--untracked-files=all", "-z"],
    )?;
    let head = has_head(dir);
    let mut files = Vec::new();
    let mut records = out.split(|b| *b == 0).filter(|r| !r.is_empty());
    while let Some(record) = records.next() {
        let line = String::from_utf8_lossy(record);
        let (path, staged, unstaged, untracked) = if let Some(path) = line.strip_prefix("? ") {
            (path.to_string(), false, true, true)
        } else if line.starts_with("1 ") || line.starts_with("2 ") || line.starts_with("u ") {
            // The path follows a fixed number of space-separated fields.
            let fields = match &line[..1] {
                "1" => 8,
                "2" => 9,
                _ => 10,
            };
            let Some(path) = line.splitn(fields + 1, ' ').nth(fields) else {
                continue;
            };
            if line.starts_with("2 ") {
                records.next();
            }
            let xy = line.get(2..4).unwrap_or("..");
            let conflicted = line.starts_with("u ");
            (
                path.to_string(),
                !conflicted && &xy[..1] != ".",
                conflicted || &xy[1..] != ".",
                false,
            )
        } else {
            continue;
        };
        if files.len() == MAX_CHANGES {
            break;
        }
        let diff = file_diff(dir, &path, head, untracked);
        let (additions, deletions) = count_lines(&diff);
        files.push(WorkingChange {
            path,
            staged,
            unstaged,
            untracked,
            diff,
            additions,
            deletions,
        });
    }
    Ok(files)
}

/// One file's diff against the last commit, or against nothing when it is
/// new; empty when git shows it as binary or it is too long.
fn file_diff(dir: &Path, path: &str, head: bool, untracked: bool) -> String {
    let null = if cfg!(windows) { "NUL" } else { "/dev/null" };
    let args: Vec<&str> = if untracked {
        vec!["diff", "--no-color", "--no-index", "--", null, path]
    } else if head {
        vec!["diff", "--no-color", "HEAD", "--", path]
    } else {
        vec!["diff", "--no-color", "--cached", "--", path]
    };
    // `--no-index` exits 1 when the files differ, which is the usual case.
    let Ok(out) = Command::new("git")
        .args(&args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
    else {
        return String::new();
    };
    if out.stdout.len() > MAX_DIFF_BYTES {
        return String::new();
    }
    match String::from_utf8(out.stdout) {
        Ok(diff) if !diff.contains("\nBinary files ") && !diff.starts_with("Binary files ") => diff,
        _ => String::new(),
    }
}

/// Lines a unified diff adds and removes.
fn count_lines(diff: &str) -> (u32, u32) {
    let (mut added, mut removed) = (0, 0);
    for line in diff.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            added += 1;
        } else if line.starts_with('-') {
            removed += 1;
        }
    }
    (added, removed)
}

/// Stages one file's changes, or takes them back out of the index.
pub fn stage(dir: &Path, path: &str, staged: bool) -> Result<(), String> {
    if staged {
        git(dir, &["add", "--", path])?;
    } else if has_head(dir) {
        git(dir, &["restore", "--staged", "--", path])?;
    } else {
        git(dir, &["rm", "--cached", "--quiet", "--", path])?;
    }
    Ok(())
}

/// Throws away one file's uncommitted changes, staged and not: a tracked
/// file goes back to the last commit, a file git does not track is
/// deleted.
pub fn discard(dir: &Path, path: &str) -> Result<(), String> {
    let tracked = has_head(dir) && git(dir, &["cat-file", "-e", &format!("HEAD:{path}")]).is_ok();
    if tracked {
        git(
            dir,
            &[
                "restore",
                "--source=HEAD",
                "--staged",
                "--worktree",
                "--",
                path,
            ],
        )?;
        return Ok(());
    }
    // Not in the last commit: unstage it if staged, then remove the file.
    let _ = git(
        dir,
        &["rm", "--cached", "--quiet", "--ignore-unmatch", "--", path],
    );
    match std::fs::remove_file(dir.join(path)) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!("cannot delete {path}: {e}")),
    }
}

pub fn create_branch(dir: &Path, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.is_empty() || git(dir, &["check-ref-format", "--branch", name]).is_err() {
        return Err(format!("{name:?} is not a valid branch name"));
    }
    let exists = git(
        dir,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/heads/{name}"),
        ],
    );
    if exists.is_ok() {
        return Err(format!("a branch named {name} already exists"));
    }
    git(dir, &["switch", "-c", name]).map(|_| ())
}

/// Stages every change, new files included, and commits it with `message`.
pub fn commit(dir: &Path, message: &str) -> Result<CommitResult, String> {
    let message = message.trim();
    if message.is_empty() {
        return Err("write a commit message first".into());
    }
    git(dir, &["add", "--all"])?;
    if git(dir, &["diff", "--cached", "--quiet"]).is_ok() && has_head(dir) {
        return Err("nothing to commit: the working tree has no changes".into());
    }
    commit_from_stdin(dir, message)?;
    let sha = String::from_utf8_lossy(&git(dir, &["rev-parse", "--short", "HEAD"])?)
        .trim()
        .to_string();
    Ok(CommitResult {
        sha,
        summary: message.lines().next().unwrap_or_default().to_string(),
    })
}

/// `git commit` reading the message from stdin, so any text is safe.
fn commit_from_stdin(dir: &Path, message: &str) -> Result<Vec<u8>, String> {
    use std::io::Write;
    let mut child = Command::new("git")
        .args(["commit", "--quiet", "--file", "-"])
        .current_dir(dir)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| format!("cannot run git: {e}"))?;
    child
        .stdin
        .take()
        .ok_or("cannot write the commit message")?
        .write_all(message.as_bytes())
        .map_err(|e| e.to_string())?;
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    if out.status.success() {
        Ok(out.stdout)
    } else {
        let mut err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        if err.is_empty() {
            err = String::from_utf8_lossy(&out.stdout).trim().to_string();
        }
        Err(err)
    }
}

fn has_head(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]).is_ok()
}

/// The installed git's version line, such as `git version 2.43.0`, or why
/// git cannot be run (PRD §6.2 Onboarding).
pub fn version() -> Result<String, String> {
    let out = git(&std::env::temp_dir(), &["--version"])?;
    Ok(String::from_utf8_lossy(&out).trim().to_string())
}

/// Makes `dir` a new git repository, as `git init` does.
pub fn init(dir: &Path) -> Result<(), String> {
    git(dir, &["init", "--quiet"]).map(|_| ())
}

/// The files of the work tree at `dir`, relative to it: tracked ones and
/// untracked ones that are not ignored.
pub fn listed_files(dir: &Path) -> Result<Vec<String>, String> {
    let out = git(
        dir,
        &[
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ],
    )?;
    let mut files: Vec<String> = out
        .split(|b| *b == 0)
        .filter(|name| !name.is_empty())
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect();
    files.dedup();
    Ok(files)
}

/// Whether `dir` is inside a git work tree.
pub fn is_repository(dir: &Path) -> bool {
    git(dir, &["rev-parse", "--is-inside-work-tree"]).is_ok()
}

/// Whether `name` is a local branch or a remote-tracking one such as
/// `origin/main`.
pub fn is_branch(dir: &Path, name: &str) -> bool {
    !name.starts_with('-')
        && ["refs/heads/", "refs/remotes/"].iter().any(|prefix| {
            git(
                dir,
                &[
                    "rev-parse",
                    "--verify",
                    "--quiet",
                    &format!("{prefix}{name}"),
                ],
            )
            .is_ok()
        })
}

/// Whether `rev` names a commit, such as a hash, a branch or `HEAD~1`.
pub fn is_commit(dir: &Path, rev: &str) -> bool {
    !rev.starts_with('-')
        && git(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                &format!("{rev}^{{commit}}"),
            ],
        )
        .is_ok()
}

/// The changed files, then the diff cut to about `limit` bytes in all.
fn files_and_diff(files: &[u8], diff: &[u8], limit: usize) -> String {
    let files = String::from_utf8_lossy(files);
    let mut diff = String::from_utf8_lossy(diff).into_owned();
    let budget = limit.saturating_sub(files.len());
    if diff.len() > budget {
        let mut end = budget;
        while !diff.is_char_boundary(end) {
            end -= 1;
        }
        diff.truncate(end);
        diff.push_str("\n[diff cut: it is longer than shown]");
    }
    format!("Changed files:\n{files}\nDiff:\n{diff}")
}

/// The uncommitted changes as the model reads them to write a message:
/// the changed files, then the diff, cut to about `limit` bytes.
pub fn describe_changes(dir: &Path, limit: usize) -> Result<String, String> {
    let files = git(dir, &["status", "--short", "--untracked-files=all"])?;
    let diff = if has_head(dir) {
        git(dir, &["diff", "HEAD"])?
    } else {
        git(dir, &["diff"])?
    };
    Ok(files_and_diff(&files, &diff, limit))
}

/// The changes already committed on the current branch since it diverged
/// from `base` (for example `"origin/main"`), in the same shape as
/// [`describe_changes`]: the changed files, then the diff, cut to about
/// `limit` bytes.
pub fn describe_branch_changes(dir: &Path, base: &str, limit: usize) -> Result<String, String> {
    describe_branch(dir, base, "HEAD", limit)
}

/// The changes committed on `branch` since it diverged from `base`, in the
/// same shape as [`describe_changes`].
pub fn describe_branch(
    dir: &Path,
    base: &str,
    branch: &str,
    limit: usize,
) -> Result<String, String> {
    let range = format!("{base}...{branch}");
    let files = git(dir, &["diff", "--stat", &range])?;
    let diff = git(dir, &["diff", &range])?;
    Ok(files_and_diff(&files, &diff, limit))
}

/// Commit `rev`: its id, author and message, then the changed files and
/// its diff in the same shape as [`describe_changes`].
pub fn describe_commit(dir: &Path, rev: &str, limit: usize) -> Result<String, String> {
    if !is_commit(dir, rev) {
        return Err(format!("{rev} is not a commit"));
    }
    let header = git(
        dir,
        &[
            "show",
            "--no-patch",
            "--format=commit %H%nAuthor: %an%n%n%B",
            rev,
        ],
    )?;
    let files = git(dir, &["show", "--format=", "--stat", rev])?;
    let diff = git(dir, &["show", "--format=", rev])?;
    Ok(format!(
        "{}\n\n{}",
        String::from_utf8_lossy(&header).trim_end(),
        files_and_diff(&files, &diff, limit)
    ))
}

/// The commits on the current branch since `since_ms` (milliseconds since
/// the Unix epoch), newest first, as `<short id> <subject>`; at most
/// `limit`.
pub fn commits_since(dir: &Path, since_ms: i64, limit: usize) -> Result<Vec<String>, String> {
    let since = format!("--since=@{}", since_ms.div_euclid(1000));
    let max = format!("--max-count={limit}");
    let out = git(dir, &["log", &since, &max, "--format=%h %s"])?;
    Ok(String::from_utf8_lossy(&out)
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(str::to_owned)
        .collect())
}

/// The remote's default branch as `origin/<name>` (read from
/// `refs/remotes/origin/HEAD`), or `"origin/main"` when that ref is
/// missing, as in a shallow clone.
pub fn default_base(dir: &Path) -> String {
    git(dir, &["symbolic-ref", "refs/remotes/origin/HEAD"])
        .ok()
        .and_then(|out| {
            String::from_utf8_lossy(&out)
                .trim()
                .strip_prefix("refs/remotes/")
                .map(str::to_string)
        })
        .unwrap_or_else(|| "origin/main".to_string())
}

/// The `(owner, repo)` of a GitHub remote URL, over HTTPS or SSH, with or
/// without a `.git` suffix. `None` when `url` is not a github.com remote.
pub fn owner_repo_from_url(url: &str) -> Option<(String, String)> {
    let path = url
        .strip_prefix("https://github.com/")
        .or_else(|| url.strip_prefix("http://github.com/"))
        .or_else(|| url.strip_prefix("git@github.com:"))
        .or_else(|| url.strip_prefix("ssh://git@github.com/"))?;
    let path = path.strip_suffix(".git").unwrap_or(path);
    let (owner, repo) = path.split_once('/')?;
    if owner.is_empty() || repo.is_empty() || repo.contains('/') {
        return None;
    }
    Some((owner.to_string(), repo.to_string()))
}

/// The `(owner, repo)` of the current branch's remote (see [`push_with`]
/// for which remote that is).
pub fn remote_owner_repo(dir: &Path) -> Result<(String, String), String> {
    let remotes = String::from_utf8_lossy(&git(dir, &["remote"])?).into_owned();
    let remotes: Vec<&str> = remotes
        .lines()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .collect();
    let remote = if remotes.contains(&"origin") {
        "origin"
    } else {
        match remotes.as_slice() {
            [only] => only,
            [] => return Err("no remote to open a pull request on".into()),
            _ => return Err("several remotes and none is named origin".into()),
        }
    };
    let url = String::from_utf8_lossy(&git(dir, &["remote", "get-url", remote])?)
        .trim()
        .to_string();
    owner_repo_from_url(&url).ok_or_else(|| format!("{url} is not a GitHub remote"))
}

/// Pushes the current branch to its remote (`origin`, or the only remote),
/// setting it as the branch's upstream.
pub fn push(dir: &Path) -> Result<PushResult, String> {
    push_with(dir, None)
}

/// Like [`push`], offering `github_token` to git as the credential for
/// github.com over HTTPS (an SSH remote uses the user's own keys).
pub fn push_with(dir: &Path, github_token: Option<&str>) -> Result<PushResult, String> {
    let branch = String::from_utf8_lossy(&git(dir, &["branch", "--show-current"])?)
        .trim()
        .to_string();
    if branch.is_empty() {
        return Err("not on a branch: check out a branch before pushing".into());
    }
    let remotes = String::from_utf8_lossy(&git(dir, &["remote"])?).into_owned();
    let remotes: Vec<&str> = remotes
        .lines()
        .map(str::trim)
        .filter(|r| !r.is_empty())
        .collect();
    let remote = if remotes.contains(&"origin") {
        "origin".to_string()
    } else {
        match remotes.as_slice() {
            [only] => only.to_string(),
            [] => return Err("no remote to push to: add one with git remote add".into()),
            _ => return Err("several remotes and none is named origin".into()),
        }
    };
    let url = String::from_utf8_lossy(&git(dir, &["remote", "get-url", &remote])?)
        .trim()
        .to_string();
    let env = github_token.map(token_env).unwrap_or_default();
    git_with(
        dir,
        &["push", "--porcelain", "--set-upstream", &remote, &branch],
        &env,
    )?;
    Ok(PushResult {
        remote,
        url,
        branch,
    })
}

/// Environment that makes git answer github.com credential requests with
/// `token`. The token travels only in `INGENIOUS_GITHUB_TOKEN`, never in
/// arguments other processes could see; git reads the helper from
/// `GIT_CONFIG_*` (git 2.31 or later).
pub fn token_env(token: &str) -> Vec<(String, String)> {
    let key = "credential.https://github.com.helper";
    vec![
        ("INGENIOUS_GITHUB_TOKEN".into(), token.into()),
        ("GIT_CONFIG_COUNT".into(), "2".into()),
        // An empty helper first, so the user's own helpers do not answer
        // instead of the connected account.
        ("GIT_CONFIG_KEY_0".into(), key.into()),
        ("GIT_CONFIG_VALUE_0".into(), String::new()),
        ("GIT_CONFIG_KEY_1".into(), key.into()),
        (
            "GIT_CONFIG_VALUE_1".into(),
            "!f() { test \"$1\" = get && echo username=x-access-token && echo \"password=$INGENIOUS_GITHUB_TOKEN\"; }; f"
                .into(),
        ),
    ]
}

/// Adds a git worktree of the repository at `repo` in the new folder
/// `path`, on a new branch `branch` started from the repository's current
/// commit (PRD §6.3 Isolated workspaces). The repository's own working copy
/// and branch are left as they are.
pub fn add_worktree(repo: &Path, path: &Path, branch: &str) -> Result<(), String> {
    if !has_head(repo) {
        return Err("the project has no commit yet: commit once before starting a worktree".into());
    }
    if git(repo, &["check-ref-format", "--branch", branch]).is_err() {
        return Err(format!("{branch:?} is not a valid branch name"));
    }
    if is_branch(repo, branch) {
        return Err(format!("a branch named {branch} already exists"));
    }
    let path = path
        .to_str()
        .ok_or_else(|| format!("{} is not a usable folder name", path.display()))?;
    git(
        repo,
        &["worktree", "add", "--quiet", "-b", branch, path, "HEAD"],
    )
    .map(|_| ())
}

/// Removes the git worktree at `path` from the repository at `repo`. Its
/// branch, and the commits on it, stay. Refused, as by git, when the
/// worktree has changes that are not committed.
pub fn remove_worktree(repo: &Path, path: &Path) -> Result<(), String> {
    let path = path
        .to_str()
        .ok_or_else(|| format!("{} is not a usable folder name", path.display()))?;
    git(repo, &["worktree", "remove", path]).map(|_| ())
}

/// Where a session's checkpoints live, one ref each (PRD 2.0 §8.3).
pub const CHECKPOINT_REFS: &str = "refs/ingenious/checkpoints";

/// A snapshot of the working tree kept under [`CHECKPOINT_REFS`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Checkpoint {
    /// Its place among the session's checkpoints, from 1.
    pub number: u32,
    /// The full ref name, such as `refs/ingenious/checkpoints/s1/1`.
    pub ref_name: String,
    /// The snapshot commit.
    pub commit: String,
    /// What it was taken for, as its commit message says.
    pub label: String,
    /// When it was taken, in seconds since the Unix epoch.
    pub created_at: i64,
    /// Kept whatever the retention setting says (#506).
    pub pinned: bool,
}

/// Where pins are kept: a ref beside each pinned checkpoint's own.
pub const CHECKPOINT_PINS: &str = "refs/ingenious/checkpoint-pins";

/// The ref folder of a session's pins.
fn pins_folder(session_id: &str) -> String {
    checkpoint_folder(session_id).replacen(CHECKPOINT_REFS, CHECKPOINT_PINS, 1)
}

/// The numbers of `session_id`'s pinned checkpoints.
fn pinned_numbers(dir: &Path, session_id: &str) -> Result<Vec<u32>, String> {
    let folder = pins_folder(session_id);
    let out = git(
        dir,
        &["for-each-ref", "--format=%(refname)", &format!("{folder}/")],
    )?;
    Ok(String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|r| r.strip_prefix(&format!("{folder}/"))?.parse().ok())
        .collect())
}

/// Pins or unpins checkpoint `number` of `session_id`, so pruning keeps or
/// may remove it.
pub fn pin_checkpoint(
    dir: &Path,
    session_id: &str,
    number: u32,
    pinned: bool,
) -> Result<Checkpoint, String> {
    let point = find_checkpoint(dir, session_id, number)?;
    let pin = format!("{}/{number}", pins_folder(session_id));
    if pinned {
        git(dir, &["update-ref", &pin, &point.commit])?;
    } else if point.pinned {
        git(dir, &["update-ref", "-d", &pin])?;
    }
    Ok(Checkpoint { pinned, ..point })
}

/// Removes, in every session, the checkpoints older than `keep_days` or
/// beyond the newest `keep_count`, as of `now` (seconds since the epoch).
/// Zero keeps all. Pinned checkpoints and each session's newest stay, so
/// numbers are never taken again. Returns how many went.
pub fn prune_checkpoints(
    dir: &Path,
    keep_days: u32,
    keep_count: u32,
    now: i64,
) -> Result<usize, String> {
    let refs = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(committerdate:unix)",
            &format!("{CHECKPOINT_REFS}/"),
        ],
    )?;
    let pins = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)",
            &format!("{CHECKPOINT_PINS}/"),
        ],
    )?;
    let pinned: std::collections::HashSet<String> = String::from_utf8_lossy(&pins)
        .lines()
        .filter_map(|r| Some(r.strip_prefix(&format!("{CHECKPOINT_PINS}/"))?.to_owned()))
        .collect();
    let mut sessions: std::collections::BTreeMap<String, Vec<(u32, i64, String)>> =
        Default::default();
    for line in String::from_utf8_lossy(&refs).lines() {
        let mut parts = line.split('\0');
        let (Some(ref_name), Some(at)) = (parts.next(), parts.next()) else {
            continue;
        };
        let Some(rest) = ref_name.strip_prefix(&format!("{CHECKPOINT_REFS}/")) else {
            continue;
        };
        let Some((session, number)) = rest.rsplit_once('/') else {
            continue;
        };
        let (Ok(number), Ok(at)) = (number.parse(), at.parse()) else {
            continue;
        };
        sessions
            .entry(session.to_owned())
            .or_default()
            .push((number, at, ref_name.to_owned()));
    }
    let cutoff = now - i64::from(keep_days) * 86_400;
    let mut removed = 0;
    for (session, mut points) in sessions {
        points.sort_by_key(|p| std::cmp::Reverse(p.0));
        for (place, (number, at, ref_name)) in points.iter().enumerate() {
            if place == 0 || pinned.contains(&format!("{session}/{number}")) {
                continue;
            }
            let too_many = keep_count > 0 && place >= keep_count as usize;
            let too_old = keep_days > 0 && *at < cutoff;
            if too_many || too_old {
                git(dir, &["update-ref", "-d", ref_name])?;
                removed += 1;
            }
        }
    }
    Ok(removed)
}

/// The ref folder of a session's checkpoints: only characters a ref allows.
fn checkpoint_folder(session_id: &str) -> String {
    let session: String = session_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{CHECKPOINT_REFS}/{session}")
}

/// Snapshots every file in `dir`'s working tree, tracked or new but not
/// ignored, as the next of `session_id`'s checkpoints, labelled `label`.
/// It goes through a temporary index, so HEAD, the index, the branch and
/// the files stay as they are. The snapshot's parent is HEAD when there is
/// one.
pub fn checkpoint(dir: &Path, session_id: &str, label: &str) -> Result<Checkpoint, String> {
    if !is_repository(dir) {
        return Err("the folder is not a git repository".into());
    }
    let label = label.trim();
    let label = if label.is_empty() {
        "Checkpoint"
    } else {
        label
    };
    let folder = checkpoint_folder(session_id);
    git(dir, &["check-ref-format", &format!("{folder}/1")])
        .map_err(|_| format!("{folder} is not a valid ref folder"))?;
    let tree = snapshot_tree(dir)?;
    let mut args = vec!["commit-tree", tree.as_str(), "-m", label];
    if has_head(dir) {
        args.extend(["-p", "HEAD"]);
    }
    let commit = String::from_utf8_lossy(&git_with(dir, &args, &checkpoint_author())?)
        .trim()
        .to_string();
    // The empty old value makes the ref only if it is new, so two
    // checkpoints taken at once cannot take the same number.
    for _ in 0..5 {
        let number = checkpoints(dir, session_id)?
            .last()
            .map_or(1, |last| last.number + 1);
        let ref_name = format!("{folder}/{number}");
        if git(dir, &["update-ref", &ref_name, &commit, ""]).is_ok() {
            let created_at =
                String::from_utf8_lossy(&git(dir, &["log", "-1", "--format=%ct", &commit])?)
                    .trim()
                    .parse()
                    .unwrap_or(0);
            return Ok(Checkpoint {
                number,
                ref_name,
                commit,
                label: label.to_string(),
                created_at,
                pinned: false,
            });
        }
    }
    Err("another checkpoint kept taking the same number; try again".into())
}

/// Who checkpoint commits are by, so they never take the user's name.
fn checkpoint_author() -> Vec<(String, String)> {
    [
        ("GIT_AUTHOR_NAME", "Ingenious"),
        ("GIT_AUTHOR_EMAIL", "checkpoints@ingenious.invalid"),
        ("GIT_COMMITTER_NAME", "Ingenious"),
        ("GIT_COMMITTER_EMAIL", "checkpoints@ingenious.invalid"),
    ]
    .iter()
    .map(|(k, v)| (k.to_string(), v.to_string()))
    .collect()
}

/// Runs `op` with a temporary index of its own, removed afterwards, so the
/// repository's index is never touched.
fn with_temp_index<T>(
    dir: &Path,
    op: impl FnOnce(&[(String, String)]) -> Result<T, String>,
) -> Result<T, String> {
    let index = String::from_utf8_lossy(&git(
        dir,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            &format!(
                "ingenious-checkpoint-{}-{:?}.index",
                std::process::id(),
                std::thread::current().id()
            )
            .replace(['(', ')'], ""),
        ],
    )?)
    .trim()
    .to_string();
    let _ = std::fs::remove_file(&index);
    let mut env = checkpoint_author();
    env.push(("GIT_INDEX_FILE".to_string(), index.clone()));
    let result = op(&env);
    let _ = std::fs::remove_file(&index);
    result
}

/// The tree of every file in the working tree, tracked or new but not
/// ignored, written without touching the index.
fn snapshot_tree(dir: &Path) -> Result<String, String> {
    let head = has_head(dir);
    with_temp_index(dir, |env| {
        if head {
            git_with(dir, &["read-tree", "HEAD"], env)?;
        }
        git_with(dir, &["add", "--all", "--", "."], env)?;
        Ok(
            String::from_utf8_lossy(&git_with(dir, &["write-tree"], env)?)
                .trim()
                .to_string(),
        )
    })
}

/// One file that differs between a checkpoint and the working tree now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointChange {
    /// `/`-separated, relative to the folder.
    pub path: String,
    /// `added`, `modified` or `deleted` since the checkpoint.
    pub change: String,
    /// Unified diff from the checkpoint to now; empty for a file git cannot
    /// show as text.
    pub diff: String,
    pub additions: u32,
    pub deletions: u32,
}

/// Checkpoint `number` of `session_id`.
fn find_checkpoint(dir: &Path, session_id: &str, number: u32) -> Result<Checkpoint, String> {
    checkpoints(dir, session_id)?
        .into_iter()
        .find(|c| c.number == number)
        .ok_or_else(|| format!("this session has no checkpoint {number}"))
}

/// What changed in the working tree since checkpoint `number`, file by
/// file, at most [`MAX_CHANGES`] files.
pub fn checkpoint_changes(
    dir: &Path,
    session_id: &str,
    number: u32,
) -> Result<Vec<CheckpointChange>, String> {
    let point = find_checkpoint(dir, session_id, number)?;
    let now = snapshot_tree(dir)?;
    let out = git(
        dir,
        &[
            "diff",
            "--no-renames",
            "--name-status",
            "-z",
            &point.commit,
            &now,
        ],
    )?;
    let mut fields = out.split(|b| *b == 0).filter(|r| !r.is_empty());
    let mut files = Vec::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        if files.len() == MAX_CHANGES {
            break;
        }
        let path = String::from_utf8_lossy(path).into_owned();
        let change = match status.first() {
            Some(b'A') => "added",
            Some(b'D') => "deleted",
            _ => "modified",
        };
        let diff = git(
            dir,
            &["diff", "--no-color", &point.commit, &now, "--", &path],
        )
        .map(|d| String::from_utf8_lossy(&d).into_owned())
        .unwrap_or_default();
        let (additions, deletions) = count_lines(&diff);
        files.push(CheckpointChange {
            path,
            change: change.to_string(),
            diff,
            additions,
            deletions,
        });
    }
    Ok(files)
}

/// Puts the working tree back as it was at checkpoint `number`: its files
/// are written back and files made since, that git does not ignore, are
/// removed. A checkpoint of the files as they are now is taken first, so
/// the restore can itself be undone; it is returned. HEAD, the branch and
/// the index stay as they are.
pub fn restore_checkpoint(dir: &Path, session_id: &str, number: u32) -> Result<Checkpoint, String> {
    let point = find_checkpoint(dir, session_id, number)?;
    let safety = checkpoint(
        dir,
        session_id,
        &format!("Before restoring checkpoint {number}"),
    )?;
    let made_since = git(
        dir,
        &[
            "diff",
            "--no-renames",
            "--name-only",
            "--diff-filter=A",
            "-z",
            &point.commit,
            &safety.commit,
        ],
    )?;
    with_temp_index(dir, |env| {
        git_with(dir, &["read-tree", &point.commit], env)?;
        git_with(dir, &["checkout-index", "--all", "--force"], env)?;
        Ok(())
    })?;
    for path in made_since.split(|b| *b == 0).filter(|r| !r.is_empty()) {
        let path = String::from_utf8_lossy(path);
        let file = dir.join(path.as_ref());
        if file.starts_with(dir) {
            let _ = std::fs::remove_file(&file);
        }
    }
    Ok(safety)
}

/// The checkpoints of `session_id`, oldest first.
pub fn checkpoints(dir: &Path, session_id: &str) -> Result<Vec<Checkpoint>, String> {
    let folder = checkpoint_folder(session_id);
    let out = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(committerdate:unix)%00%(subject)",
            &format!("{folder}/"),
        ],
    )?;
    let mut found: Vec<Checkpoint> = String::from_utf8_lossy(&out)
        .lines()
        .filter_map(|line| {
            let mut parts = line.split('\0');
            let ref_name = parts.next()?;
            let commit = parts.next()?;
            let created_at = parts.next()?.parse().ok()?;
            let label = parts.next().unwrap_or_default();
            let number = ref_name.strip_prefix(&format!("{folder}/"))?.parse().ok()?;
            Some(Checkpoint {
                number,
                ref_name: ref_name.to_string(),
                commit: commit.to_string(),
                label: label.to_string(),
                created_at,
                pinned: false,
            })
        })
        .collect();
    let pins = pinned_numbers(dir, session_id)?;
    for point in &mut found {
        point.pinned = pins.contains(&point.number);
    }
    found.sort_by_key(|c| c.number);
    Ok(found)
}
