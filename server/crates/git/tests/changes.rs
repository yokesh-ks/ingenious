//! The changed files the workspace panel lists, stages and discards
//! (Issue #627).

use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

fn run(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=Test", "-c", "user.email=test@example.com"])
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

fn repo() -> PathBuf {
    static N: AtomicUsize = AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "ig-git-changes-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&dir).unwrap();
    run(&dir, &["init", "-q", "-b", "main"]);
    fs::write(dir.join("a.txt"), "one\ntwo\n").unwrap();
    run(&dir, &["add", "a.txt"]);
    run(&dir, &["commit", "-q", "-m", "first"]);
    dir
}

#[test]
fn changes_list_edited_and_new_files_with_their_diffs() {
    let dir = repo();
    fs::write(dir.join("a.txt"), "one\n2\n").unwrap();
    fs::create_dir_all(dir.join("src")).unwrap();
    fs::write(dir.join("src/new file.rs"), "fn x() {}\n").unwrap();

    let files = git::changes(&dir).unwrap();

    assert_eq!(files.len(), 2, "{files:?}");
    let a = &files[0];
    assert_eq!(a.path, "a.txt");
    assert!(!a.staged && a.unstaged && !a.untracked);
    assert_eq!((a.additions, a.deletions), (1, 1));
    assert!(
        a.diff.contains("-two") && a.diff.contains("+2"),
        "{}",
        a.diff
    );
    let new = &files[1];
    assert_eq!(new.path, "src/new file.rs");
    assert!(new.untracked && new.unstaged);
    assert_eq!((new.additions, new.deletions), (1, 0));
}

#[test]
fn a_file_is_staged_and_unstaged() {
    let dir = repo();
    fs::write(dir.join("a.txt"), "one\n").unwrap();

    git::stage(&dir, "a.txt", true).unwrap();
    let files = git::changes(&dir).unwrap();
    assert!(files[0].staged && !files[0].unstaged, "{files:?}");
    assert_eq!(files[0].deletions, 1);

    git::stage(&dir, "a.txt", false).unwrap();
    let files = git::changes(&dir).unwrap();
    assert!(!files[0].staged && files[0].unstaged, "{files:?}");
}

#[test]
fn discarding_restores_a_tracked_file_and_deletes_a_new_one() {
    let dir = repo();
    fs::write(dir.join("a.txt"), "changed\n").unwrap();
    git::stage(&dir, "a.txt", true).unwrap();
    fs::write(dir.join("b.txt"), "new\n").unwrap();
    fs::write(dir.join("c.txt"), "staged new\n").unwrap();
    git::stage(&dir, "c.txt", true).unwrap();

    git::discard(&dir, "a.txt").unwrap();
    git::discard(&dir, "b.txt").unwrap();
    git::discard(&dir, "c.txt").unwrap();

    assert_eq!(fs::read_to_string(dir.join("a.txt")).unwrap(), "one\ntwo\n");
    assert!(!dir.join("b.txt").exists());
    assert!(!dir.join("c.txt").exists());
    assert!(git::changes(&dir).unwrap().is_empty());
}

#[test]
fn a_binary_file_is_listed_without_a_diff() {
    let dir = repo();
    fs::write(dir.join("img.bin"), [0u8, 159, 146, 150]).unwrap();
    let files = git::changes(&dir).unwrap();
    assert_eq!(files[0].path, "img.bin");
    assert!(files[0].diff.is_empty());
}
