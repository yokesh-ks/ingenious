//! `ingenious exec --json` run as a process: stdout holds one JSON object
//! and the exit code says how the run ended (PRD §6.1 Headless mode).

use std::{path::PathBuf, process::Command};

fn temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ig-exec-bin-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Runs `exec --json` for `task` in `folder` with no provider key, and
/// returns the exit code and stdout.
fn exec_json(data: &std::path::Path, folder: &std::path::Path, task: &str) -> (i32, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_ingenious-server"));
    command
        .args(["exec", task, "--json", "--cd"])
        .arg(folder)
        .arg("--db-path")
        .arg(data.join("ingenious.db"))
        .env("INGENIOUS_DATA_DIR", data);
    for (key, _) in std::env::vars() {
        if key.ends_with("_API_KEY") {
            command.env_remove(key);
        }
    }
    let output = command.output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn a_run_that_cannot_start_prints_its_failure_as_json() {
    let data = temp_dir("data");
    let plain = temp_dir("plain");
    let repo = temp_dir("repo");
    std::fs::create_dir_all(repo.join(".git")).unwrap();

    for folder in [&plain, &repo] {
        let (code, stdout) = exec_json(&data, folder, "list the files");

        assert_eq!(code, 1, "{stdout}");
        let lines: Vec<&str> = stdout.lines().collect();
        assert_eq!(lines.len(), 1, "stdout holds one object: {stdout}");
        let report: serde_json::Value = serde_json::from_str(lines[0]).unwrap();
        assert_eq!(report["version"], 1);
        assert_eq!(report["status"], "failed");
        assert_eq!(report["exit_code"], 1);
        assert_eq!(report["error"]["code"], "START_FAILED");
        assert_eq!(report["changed_files"], serde_json::json!([]));
    }
    // Outside a git repository the folder is refused; in one, the missing
    // provider is.
    let (_, stdout) = exec_json(&data, &repo, "list the files");
    let report: serde_json::Value = serde_json::from_str(stdout.trim()).unwrap();
    assert!(
        report["error"]["message"]
            .as_str()
            .unwrap()
            .contains("provider"),
        "{report}"
    );

    for dir in [data, plain, repo] {
        std::fs::remove_dir_all(dir).unwrap();
    }
}
