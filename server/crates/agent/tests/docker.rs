//! The Docker execution backend (#516). The script is checked against a
//! stand-in `docker` that records its calls; a real container runs only
//! where a Docker daemon answers.

use std::path::{Path, PathBuf};
use std::process::Command;

use agent::docker::{self, DockerBackend};
use agent::sandbox::{Policy, Sandbox};

fn backend() -> DockerBackend {
    DockerBackend {
        image: "rust:1.85".into(),
        session_id: "s1".into(),
    }
}

fn policy(root: &Path) -> Policy {
    Policy {
        writable: vec![root.to_path_buf()],
        read_only: vec![PathBuf::from("/other/repo")],
        docker: Some(backend()),
        ..Default::default()
    }
}

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ig-docker-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

#[test]
fn image_names_docker_takes_are_accepted_and_others_refused() {
    for good in [
        "rust",
        "rust:1.85",
        "ghcr.io/org/tool@sha256:abc",
        "node:22-slim",
    ] {
        assert!(docker::valid_image(good), "{good}");
    }
    for bad in ["", "-it", "rust; rm -rf /", "a b", "$(x)", &"a".repeat(256)] {
        assert!(!docker::valid_image(bad), "{bad}");
    }
}

#[test]
fn the_container_mounts_the_folders_has_no_network_and_is_named_per_setup() {
    let policy = policy(Path::new("/work/app"));
    let run = docker::run_command(&backend(), &policy, Path::new("/work/app"));
    assert!(run.contains("--network none"), "{run}");
    assert!(run.contains("source=/work/app,target=/work/app'"), "{run}");
    assert!(
        run.contains("source=/other/repo,target=/other/repo,readonly"),
        "{run}"
    );
    assert!(run.contains("'ingenious.session=s1'"), "{run}");
    assert!(run.contains("--rm") && run.contains("'rust:1.85'"), "{run}");

    let open = Policy {
        network: true,
        ..policy.clone()
    };
    assert!(!docker::run_command(&backend(), &open, Path::new("/work/app")).contains("--network"));
    let a = docker::container_name(&backend(), &policy);
    assert_eq!(a, docker::container_name(&backend(), &policy));
    assert_ne!(a, docker::container_name(&backend(), &open));
    assert!(a.starts_with("ingenious-s1-"), "{a}");
}

#[test]
fn a_docker_policy_runs_in_the_container_whatever_the_local_sandbox() {
    let policy = policy(Path::new("/work/app"));
    let unavailable = Sandbox::Unavailable("no bwrap".into());
    let (program, args) = unavailable.command(&policy, "make test").unwrap();
    assert_eq!(program, PathBuf::from("/bin/sh"));
    assert_eq!(args.last().map(String::as_str), Some("make test"));
    assert!(args[1].contains("docker exec"), "{}", args[1]);
}

/// A stand-in `docker` that logs each call, reports no running container,
/// and runs an `exec`'s command on the host.
fn fake_docker(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let script = bin.join("docker");
    std::fs::write(
        &script,
        "#!/bin/sh\n\
         echo \"$1\" >> \"$DOCKER_LOG\"\n\
         case \"$1\" in\n\
           container) exit 1 ;;\n\
           run) echo started ;;\n\
           ps) echo c1 ;;\n\
           rm) echo \"removed $3\" >> \"$DOCKER_LOG\" ;;\n\
           exec) shift; shift 2; shift; exec \"$@\" ;;\n\
         esac\n",
    )
    .unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
    bin
}

fn with_fake(dir: &Path, program: &Path, args: &[String]) -> (String, String) {
    let bin = fake_docker(dir);
    let log = dir.join("docker.log");
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let out = Command::new(program)
        .args(args)
        .env("PATH", path)
        .env("DOCKER_LOG", &log)
        .output()
        .unwrap();
    (
        String::from_utf8_lossy(&out.stdout).into_owned(),
        std::fs::read_to_string(&log).unwrap_or_default(),
    )
}

#[test]
fn a_command_starts_the_container_once_needed_then_runs_inside_it() {
    let dir = scratch("run");
    let (program, args) = docker::command(&backend(), &policy(&dir), "echo \"it's $((1+1))\"");
    let (out, log) = with_fake(&dir, &program, &args);
    assert_eq!(out.trim(), "it's 2");
    assert_eq!(
        log.lines().collect::<Vec<_>>(),
        ["container", "run", "exec"]
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn closing_a_session_removes_its_containers() {
    let dir = scratch("stop");
    let args = vec!["-c".to_string(), docker::stop_script("s1")];
    let (_, log) = with_fake(&dir, Path::new("/bin/sh"), &args);
    assert_eq!(log.lines().collect::<Vec<_>>(), ["ps", "rm", "removed c1"]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_real_container_runs_the_command_with_the_folder_mounted() {
    if !docker::available() {
        eprintln!("skipped: no Docker daemon here");
        return;
    }
    let dir = scratch("real");
    std::fs::write(dir.join("hello.txt"), "from the host").unwrap();
    let backend = DockerBackend {
        image: "alpine:3".into(),
        session_id: format!("test-{}", std::process::id()),
    };
    let policy = Policy {
        writable: vec![dir.clone()],
        docker: Some(backend.clone()),
        ..Default::default()
    };
    let (program, args) = docker::command(&backend, &policy, "cat hello.txt");
    let out = Command::new(program).args(args).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "from the host");
    let _ = Command::new("/bin/sh")
        .args(["-c", &docker::stop_script(&backend.session_id)])
        .status();
    let _ = std::fs::remove_dir_all(&dir);
}
