//! A session's own worktree (PRD §6.3 Isolated workspaces).

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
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

/// A fresh temp folder holding a repository with one commit, and room
/// beside it for worktrees.
fn repo() -> (PathBuf, PathBuf) {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-gitw-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let repo = dir.join("repo");
    fs::create_dir_all(&repo).unwrap();
    run(&repo, &["init", "-q", "-b", "main"]);
    run(&repo, &["config", "user.name", "Test"]);
    run(&repo, &["config", "user.email", "test@example.com"]);
    fs::write(repo.join("a.txt"), "one\n").unwrap();
    run(&repo, &["add", "."]);
    run(&repo, &["commit", "-q", "-m", "first"]);
    (repo, dir.join("worktrees"))
}

#[test]
fn a_worktree_gets_a_new_branch_and_leaves_the_working_copy_alone() {
    let (repo, worktrees) = repo();
    let path = worktrees.join("s1");

    git::add_worktree(&repo, &path, "ingenious/s1").unwrap();

    assert_eq!(fs::read_to_string(path.join("a.txt")).unwrap(), "one\n");
    assert_eq!(run(&path, &["branch", "--show-current"]), "ingenious/s1");
    assert_eq!(run(&repo, &["branch", "--show-current"]), "main");
    fs::write(path.join("b.txt"), "two\n").unwrap();
    assert_eq!(run(&repo, &["status", "--porcelain"]), "");
    assert!(!repo.join("b.txt").exists());
}

#[test]
fn a_taken_branch_or_a_repository_without_commits_is_refused() {
    let (repo, worktrees) = repo();
    assert!(git::add_worktree(&repo, &worktrees.join("x"), "main")
        .unwrap_err()
        .contains("already exists"));
    assert!(git::add_worktree(&repo, &worktrees.join("y"), "bad name")
        .unwrap_err()
        .contains("not a valid"));

    let empty = worktrees.join("empty");
    fs::create_dir_all(&empty).unwrap();
    run(&empty, &["init", "-q"]);
    assert!(
        git::add_worktree(&empty, &worktrees.join("z"), "ingenious/z")
            .unwrap_err()
            .contains("no commit")
    );
}

#[test]
fn removing_a_worktree_keeps_its_branch_and_refuses_uncommitted_changes() {
    let (repo, worktrees) = repo();
    let path = worktrees.join("s2");
    git::add_worktree(&repo, &path, "ingenious/s2").unwrap();
    fs::write(path.join("b.txt"), "two\n").unwrap();

    assert!(git::remove_worktree(&repo, &path).is_err());
    assert!(path.is_dir());

    run(&path, &["add", "."]);
    run(&path, &["commit", "-q", "-m", "second"]);
    git::remove_worktree(&repo, &path).unwrap();

    assert!(!path.exists());
    assert!(git::is_branch(&repo, "ingenious/s2"));
    assert_eq!(run(&repo, &["show", "ingenious/s2:b.txt"]), "two");
}
