//! Helpers that feed a pull request draft (PRD §6.2 Pull requests).

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn temp(name: &str) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ingenious-pr-{}-{}-{name}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    dir
}

/// A bare remote and a clone of it with one commit on `main`.
fn setup() -> (PathBuf, PathBuf) {
    let remote = temp("remote");
    run(&remote, &["init", "-q", "--bare", "-b", "main"]);
    let local = temp("local");
    run(&local, &["init", "-q", "-b", "main"]);
    run(
        &local,
        &["remote", "add", "origin", remote.to_str().unwrap()],
    );
    fs::write(local.join("a.txt"), "a").unwrap();
    run(&local, &["add", "."]);
    run(&local, &["commit", "-q", "-m", "first"]);
    run(&local, &["push", "-q", "origin", "main"]);
    (remote, local)
}

#[test]
fn describe_branch_changes_covers_only_commits_since_base() {
    let (_, local) = setup();
    run(&local, &["switch", "-q", "-c", "feat/x"]);
    fs::write(local.join("b.txt"), "b content").unwrap();
    run(&local, &["add", "."]);
    run(&local, &["commit", "-q", "-m", "second"]);

    let out = git::describe_branch_changes(&local, "main", 10_000).unwrap();

    assert!(out.contains("b.txt"), "{out}");
    assert!(out.contains("b content"), "{out}");
    assert!(!out.contains("a.txt"), "{out}");
}

#[test]
fn describe_branch_changes_is_cut_to_the_byte_limit() {
    let (_, local) = setup();
    run(&local, &["switch", "-q", "-c", "feat/y"]);
    fs::write(local.join("b.txt"), "x".repeat(1000)).unwrap();
    run(&local, &["add", "."]);
    run(&local, &["commit", "-q", "-m", "second"]);

    let out = git::describe_branch_changes(&local, "main", 200).unwrap();

    assert!(out.contains("[diff cut: it is longer than shown]"), "{out}");
}

#[test]
fn default_base_reads_the_remote_head() {
    let (remote, local) = setup();
    run(&remote, &["symbolic-ref", "HEAD", "refs/heads/main"]);
    run(&local, &["remote", "set-head", "origin", "main"]);

    assert_eq!(git::default_base(&local), "origin/main");
}

#[test]
fn default_base_falls_back_without_a_remote_head_ref() {
    let dir = temp("no-head");
    run(&dir, &["init", "-q", "-b", "main"]);
    run(&dir, &["remote", "add", "origin", "https://example.com/x"]);

    assert_eq!(git::default_base(&dir), "origin/main");
}

#[test]
fn remote_owner_repo_parses_https_and_ssh_github_urls() {
    assert_eq!(
        git::owner_repo_from_url("https://github.com/acme/widgets"),
        Some(("acme".to_string(), "widgets".to_string()))
    );
    assert_eq!(
        git::owner_repo_from_url("https://github.com/acme/widgets.git"),
        Some(("acme".to_string(), "widgets".to_string()))
    );
    assert_eq!(
        git::owner_repo_from_url("git@github.com:acme/widgets.git"),
        Some(("acme".to_string(), "widgets".to_string()))
    );
    assert_eq!(
        git::owner_repo_from_url("https://gitlab.com/acme/widgets"),
        None
    );
}

#[test]
fn remote_owner_repo_reads_the_project_s_origin() {
    let (_, local) = setup();
    run(
        &local,
        &[
            "remote",
            "set-url",
            "origin",
            "git@github.com:acme/widgets.git",
        ],
    );

    assert_eq!(
        git::remote_owner_repo(&local).unwrap(),
        ("acme".to_string(), "widgets".to_string())
    );
}

#[test]
fn remote_owner_repo_without_a_remote_is_an_error() {
    let dir = temp("alone");
    run(&dir, &["init", "-q", "-b", "main"]);
    assert!(git::remote_owner_repo(&dir)
        .unwrap_err()
        .contains("no remote"));
}
