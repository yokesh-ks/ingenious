//! Checkpoints of the working tree (PRD 2.0 §8.3).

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

/// A fresh repository, with one commit when `commit` is true.
fn repo(commit: bool) -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let repo = std::env::temp_dir().join(format!(
        "ig-gitc-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&repo);
    fs::create_dir_all(&repo).unwrap();
    run(&repo, &["init", "-q", "-b", "main"]);
    run(&repo, &["config", "user.name", "Test"]);
    run(&repo, &["config", "user.email", "test@example.com"]);
    if commit {
        fs::write(repo.join("a.txt"), "one\n").unwrap();
        fs::write(repo.join(".gitignore"), "secret.txt\n").unwrap();
        run(&repo, &["add", "."]);
        run(&repo, &["commit", "-q", "-m", "first"]);
    }
    repo
}

#[test]
fn a_checkpoint_keeps_every_change_and_leaves_head_and_the_index_alone() {
    let repo = repo(true);
    fs::write(repo.join("a.txt"), "one\ntwo\n").unwrap();
    fs::write(repo.join("staged.txt"), "staged\n").unwrap();
    run(&repo, &["add", "staged.txt"]);
    fs::write(repo.join("new.txt"), "new\n").unwrap();
    fs::write(repo.join("secret.txt"), "hidden\n").unwrap();
    let head = run(&repo, &["rev-parse", "HEAD"]);
    let status = run(&repo, &["status", "--porcelain"]);
    let index = run(&repo, &["ls-files", "--stage"]);

    let point = git::checkpoint(&repo, "s 1/x", "Session start").unwrap();

    assert_eq!(point.ref_name, "refs/ingenious/checkpoints/s_1_x/1");
    assert_eq!((point.number, point.label.as_str()), (1, "Session start"));
    assert!(point.created_at > 0);
    assert_eq!(run(&repo, &["rev-parse", "HEAD"]), head);
    assert_eq!(run(&repo, &["status", "--porcelain"]), status);
    assert_eq!(run(&repo, &["ls-files", "--stage"]), index);
    assert_eq!(run(&repo, &["branch", "--show-current"]), "main");
    let files = run(&repo, &["ls-tree", "-r", "--name-only", &point.commit]);
    assert_eq!(
        files.lines().collect::<Vec<_>>(),
        [".gitignore", "a.txt", "new.txt", "staged.txt"]
    );
    assert_eq!(
        run(&repo, &["show", &format!("{}:a.txt", point.commit)]),
        "one\ntwo"
    );
    assert_eq!(
        run(&repo, &["rev-parse", &format!("{}^", point.commit)]),
        head
    );
    assert_eq!(
        run(&repo, &["log", "-1", "--format=%s", &point.ref_name]),
        "Session start"
    );
}

#[test]
fn checkpoints_are_listed_in_order_for_their_session_only() {
    let repo = repo(true);
    let first = git::checkpoint(&repo, "s1", "Session start").unwrap();
    fs::write(repo.join("a.txt"), "changed\n").unwrap();
    let second = git::checkpoint(&repo, "s1", "Before refactor").unwrap();
    let other = git::checkpoint(&repo, "s10", "Session start").unwrap();
    for _ in 3..12 {
        git::checkpoint(&repo, "s1", "more").unwrap();
    }

    let listed = git::checkpoints(&repo, "s1").unwrap();

    assert_eq!(listed.len(), 11);
    assert_eq!(listed[0], first);
    assert_eq!(listed[1].label, "Before refactor");
    assert_eq!(listed[1], second);
    assert!(listed[10].ref_name.ends_with("/s1/11"));
    assert!(!listed.contains(&other));
    assert_eq!(git::checkpoints(&repo, "s10").unwrap(), [other]);
}

#[test]
fn a_repository_without_commits_gets_a_root_checkpoint_and_a_plain_folder_is_refused() {
    let repo = repo(false);
    fs::write(repo.join("a.txt"), "one\n").unwrap();

    let point = git::checkpoint(&repo, "s1", "Session start").unwrap();

    assert_eq!(run(&repo, &["rev-list", "--count", &point.commit]), "1");
    assert_eq!(run(&repo, &["ls-files"]), "");
    let outside = std::env::temp_dir().join(format!("ig-gitc-plain-{}", std::process::id()));
    let _ = fs::remove_dir_all(&outside);
    fs::create_dir_all(&outside).unwrap();
    assert!(git::checkpoint(&outside, "s1", "x").is_err());
}

#[test]
fn changes_since_a_checkpoint_are_listed_file_by_file() {
    let repo = repo(true);
    git::checkpoint(&repo, "s1", "Session start").unwrap();
    fs::write(repo.join("a.txt"), "one\nmore\n").unwrap();
    fs::write(repo.join("b.txt"), "new\n").unwrap();
    fs::remove_file(repo.join(".gitignore")).unwrap();
    fs::write(repo.join("secret.txt"), "now visible\n").unwrap();

    let changes = git::checkpoint_changes(&repo, "s1", 1).unwrap();

    let summary: Vec<_> = changes
        .iter()
        .map(|c| (c.path.as_str(), c.change.as_str(), c.additions, c.deletions))
        .collect();
    assert_eq!(
        summary,
        [
            (".gitignore", "deleted", 0, 1),
            ("a.txt", "modified", 1, 0),
            ("b.txt", "added", 1, 0),
            ("secret.txt", "added", 1, 0),
        ]
    );
    assert!(changes[1].diff.contains("+more"), "{}", changes[1].diff);
    assert_eq!(run(&repo, &["ls-files"]), ".gitignore\na.txt");
    assert!(git::checkpoint_changes(&repo, "s1", 9)
        .unwrap_err()
        .contains("no checkpoint 9"));
}

#[test]
fn restoring_puts_the_files_back_after_saving_them_and_can_be_undone() {
    let repo = repo(true);
    fs::write(repo.join("kept.txt"), "kept\n").unwrap();
    git::checkpoint(&repo, "s1", "Session start").unwrap();
    let head = run(&repo, &["rev-parse", "HEAD"]);
    fs::write(repo.join("a.txt"), "broken\n").unwrap();
    fs::remove_file(repo.join("kept.txt")).unwrap();
    fs::create_dir_all(repo.join("src")).unwrap();
    fs::write(repo.join("src/new.rs"), "fn x() {}\n").unwrap();
    fs::write(repo.join("secret.txt"), "ignored stays\n").unwrap();
    run(&repo, &["add", "a.txt"]);
    let index = run(&repo, &["ls-files", "--stage"]);

    let safety = git::restore_checkpoint(&repo, "s1", 1).unwrap();

    assert_eq!(safety.number, 2);
    assert_eq!(safety.label, "Before restoring checkpoint 1");
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "one\n");
    assert_eq!(fs::read_to_string(repo.join("kept.txt")).unwrap(), "kept\n");
    assert!(!repo.join("src/new.rs").exists());
    assert_eq!(
        fs::read_to_string(repo.join("secret.txt")).unwrap(),
        "ignored stays\n"
    );
    assert_eq!(run(&repo, &["rev-parse", "HEAD"]), head);
    assert_eq!(run(&repo, &["ls-files", "--stage"]), index);
    assert!(git::checkpoint_changes(&repo, "s1", 1).unwrap().is_empty());

    git::restore_checkpoint(&repo, "s1", 2).unwrap();
    assert_eq!(fs::read_to_string(repo.join("a.txt")).unwrap(), "broken\n");
    assert_eq!(
        fs::read_to_string(repo.join("src/new.rs")).unwrap(),
        "fn x() {}\n"
    );
    assert!(!repo.join("kept.txt").exists());
}

#[test]
fn pruning_keeps_pins_the_newest_and_whatever_the_limits_allow() {
    let repo = repo(true);
    for n in 0..4 {
        fs::write(repo.join("a.txt"), format!("{n}\n")).unwrap();
        git::checkpoint(&repo, "s1", &format!("point {n}")).unwrap();
    }
    git::checkpoint(&repo, "s2", "other").unwrap();
    let pinned = git::pin_checkpoint(&repo, "s1", 1, true).unwrap();
    assert!(pinned.pinned);
    assert!(git::checkpoints(&repo, "s1").unwrap()[0].pinned);
    let now = git::checkpoints(&repo, "s1").unwrap()[3].created_at;

    // Keep two per session: 2 goes, 1 is pinned, 3 and 4 stay.
    assert_eq!(git::prune_checkpoints(&repo, 0, 2, now).unwrap(), 1);
    let left: Vec<u32> = git::checkpoints(&repo, "s1")
        .unwrap()
        .iter()
        .map(|c| c.number)
        .collect();
    assert_eq!(left, [1, 3, 4]);
    // Everything is a day old a year on: only pins and the newest stay.
    assert_eq!(
        git::prune_checkpoints(&repo, 1, 0, now + 365 * 86_400).unwrap(),
        1
    );
    let left: Vec<u32> = git::checkpoints(&repo, "s1")
        .unwrap()
        .iter()
        .map(|c| c.number)
        .collect();
    assert_eq!(left, [1, 4]);
    assert_eq!(git::checkpoints(&repo, "s2").unwrap().len(), 1);
    // Unpinned, the old one goes too, and the next number is still new.
    git::pin_checkpoint(&repo, "s1", 1, false).unwrap();
    git::prune_checkpoints(&repo, 1, 0, now + 365 * 86_400).unwrap();
    assert_eq!(git::checkpoint(&repo, "s1", "next").unwrap().number, 5);
    assert_eq!(git::prune_checkpoints(&repo, 0, 0, now).unwrap(), 0);
}
