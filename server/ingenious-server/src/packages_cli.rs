//! The package commands (PRD 2.0 §4.1): `search`, `info` and `list` read a
//! registry and the installed packages; `install`, `update`, `remove`,
//! `verify` and `trust` manage them; `init`, `lint`, `publish` and `keygen`
//! write and publish packages.
//!
//! The registry is `--registry <folder or git URL>`, or the
//! `INGENIOUS_REGISTRY` environment variable. A git URL is cloned once into
//! the data folder and brought up to date on each use. Installed packages
//! live in `<data folder>/packages`, with the `ingenious.lock` of what is
//! installed; every archive is checked against its published integrity.

use std::path::{Path, PathBuf};
use std::process::Command;

use packages::{
    add_trusted, installed, load_trusted, Change, Manifest, PackageInfo, Registry, Store, Summary,
    Trust, TrustedKey, Verified,
};
use semver::VersionReq;

/// The environment variable that names the registry when `--registry` is
/// not given.
pub const REGISTRY_ENV: &str = "INGENIOUS_REGISTRY";

#[derive(clap::Args, Debug)]
pub struct Source {
    /// The package registry: a folder, or a git repository URL
    #[arg(long)]
    pub registry: Option<String>,
}

#[derive(clap::Subcommand, Debug)]
pub enum PackageCommand {
    /// List the registry's packages that match some text
    Search {
        /// Text to look for in package ids, names and descriptions
        text: Option<String>,
        #[command(flatten)]
        source: Source,
    },
    /// Show a package's versions, permissions and dependencies
    Info {
        /// The package's id or name
        package: String,
        #[command(flatten)]
        source: Source,
    },
    /// List the installed packages
    List,
    /// Install a package and what it needs, checking each archive
    Install {
        /// The package's id or name, optionally with a version range after
        /// `@`, such as `dev.ingenious.dot-matrix@^1.2`
        package: String,
        #[command(flatten)]
        source: Source,
        /// Install packages that carry no signature
        #[arg(long)]
        allow_unsigned: bool,
    },
    /// Move installed packages to their newest compatible version
    Update {
        /// One package's id or name; every installed package when left out
        package: Option<String>,
        #[command(flatten)]
        source: Source,
        /// Install packages that carry no signature
        #[arg(long)]
        allow_unsigned: bool,
    },
    /// Remove an installed package
    Remove {
        /// The package's id
        package: String,
    },
    /// Check an installed package's files, integrity and signature
    Verify {
        /// The package's id
        package: String,
    },
    /// Start a new package in a new folder
    Init {
        /// The package's name, such as `@scope/name`
        name: String,
        /// The package type
        #[arg(long = "type", default_value = "tool")]
        kind: String,
        /// The reverse-domain id; `local.<name>` when left out
        #[arg(long)]
        id: Option<String>,
        /// The author; your git user name when left out
        #[arg(long)]
        author: Option<String>,
        /// The folder to write; `./<name>` when left out
        #[arg(long)]
        dir: Option<PathBuf>,
    },
    /// Copy a package's source pattern into this project, so you own the
    /// files
    Add {
        /// `<package>/<pattern>`, such as `ai-elements/dot-matrix`
        spec: String,
        /// The project folder to copy into
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        /// Replace files that are already there
        #[arg(long)]
        force: bool,
    },
    /// Report what would stop a package being published
    Lint {
        /// The package folder
        #[arg(default_value = ".")]
        dir: PathBuf,
    },
    /// Pack a package into a registry folder, with its integrity and signature
    Publish {
        /// The package folder
        #[arg(default_value = ".")]
        dir: PathBuf,
        /// The registry folder to publish into (a git checkout is fine; it is
        /// not pushed)
        #[arg(long)]
        registry: PathBuf,
        /// The Ed25519 signing key made by `ingenious keygen`; unsigned when
        /// left out
        #[arg(long)]
        key: Option<PathBuf>,
    },
    /// Make an Ed25519 signing key for publishing, and print its public key
    Keygen {
        /// Where to write the private key
        path: PathBuf,
    },
    /// Trust a publisher's signing key, or list the trusted keys
    Trust {
        /// The publisher's public key (base64); lists the trusted keys when
        /// left out
        key: Option<String>,
        /// Who the key belongs to
        #[arg(long)]
        name: Option<String>,
    },
}

/// The installed packages' folder.
pub fn installed_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("packages")
}

/// Runs `command`, returning what to print, or why it failed.
pub fn run(command: &PackageCommand, data_dir: &Path) -> Result<String, String> {
    match command {
        PackageCommand::Search { text, source } => {
            let registry = open(source, data_dir)?;
            Ok(render_search(
                &registry.search(text.as_deref().unwrap_or("")),
            ))
        }
        PackageCommand::Info { package, source } => {
            let registry = open(source, data_dir)?;
            let info = registry.info(package).map_err(|e| e.to_string())?;
            Ok(render_info(&info))
        }
        PackageCommand::List => {
            let found = installed(&installed_dir(data_dir)).map_err(|e| e.to_string())?;
            Ok(render_list(&found))
        }
        PackageCommand::Install {
            package,
            source,
            allow_unsigned,
        } => {
            let registry = open(source, data_dir)?;
            let (name, req) = parse_spec(package)?;
            let id = registry.info(name).map_err(|e| e.to_string())?.id;
            let store = store(data_dir, *allow_unsigned)?;
            let changes = store
                .install(&registry, &id, &req)
                .map_err(|e| e.to_string())?;
            Ok(render_changes(
                &changes,
                &format!("{id} is already installed."),
            ))
        }
        PackageCommand::Update {
            package,
            source,
            allow_unsigned,
        } => {
            let registry = open(source, data_dir)?;
            let id = match package {
                Some(name) => Some(registry.info(name).map_err(|e| e.to_string())?.id),
                None => None,
            };
            let store = store(data_dir, *allow_unsigned)?;
            let changes = store
                .update(&registry, id.as_deref())
                .map_err(|e| e.to_string())?;
            Ok(render_changes(&changes, "Everything is up to date."))
        }
        PackageCommand::Remove { package } => {
            let store = store(data_dir, false)?;
            let changes = store.remove(package).map_err(|e| e.to_string())?;
            Ok(render_changes(&changes, ""))
        }
        PackageCommand::Verify { package } => {
            let verified = store(data_dir, false)?
                .verify(package)
                .map_err(|e| e.to_string())?;
            Ok(render_verified(&verified))
        }
        PackageCommand::Init {
            name,
            kind,
            id,
            author,
            dir,
        } => {
            let author = match author {
                Some(author) => author.clone(),
                None => git_user()
                    .ok_or("say who the author is with --author (git has no user.name)")?,
            };
            let slug = name.rsplit('/').next().unwrap_or(name);
            let dir = dir.clone().unwrap_or_else(|| PathBuf::from(slug));
            packages::init(&dir, name, kind, id.as_deref(), &author).map_err(|e| e.to_string())?;
            Ok(format!(
                "Started {name} in {}. Edit its description, then run `ingenious lint`.",
                dir.display()
            ))
        }
        PackageCommand::Add { spec, dir, force } => {
            let added = packages::add(&installed_dir(data_dir), dir, spec, *force)
                .map_err(|e| e.to_string())?;
            let mut out = format!(
                "Copied {} {} pattern `{}`:",
                added.name, added.version, added.pattern
            );
            for file in &added.files {
                let note = if added.replaced.contains(file) {
                    " (replaced)"
                } else {
                    ""
                };
                out.push_str(&format!("\n  {}{note}", file.display()));
            }
            Ok(out)
        }
        PackageCommand::Lint { dir } => {
            let problems = packages::lint(dir);
            if problems.is_empty() {
                Ok("No problems found.".to_owned())
            } else {
                let count = match problems.len() {
                    1 => "1 problem".to_owned(),
                    n => format!("{n} problems"),
                };
                Err(format!("{count}:\n{}", problems.join("\n")))
            }
        }
        PackageCommand::Publish { dir, registry, key } => {
            if is_git_url(&registry.to_string_lossy()) {
                return Err("publish into a registry folder; clone a git registry first".into());
            }
            let key = match key {
                Some(path) => Some(
                    std::fs::read(path)
                        .map_err(|e| format!("cannot read {}: {e}", path.display()))?,
                ),
                None => None,
            };
            let published =
                packages::publish(dir, registry, key.as_deref()).map_err(|e| e.to_string())?;
            let signed = if published.signed {
                "signed"
            } else {
                "unsigned; installs will need --allow-unsigned"
            };
            Ok(format!(
                "Published {} {} ({} files, {}, {signed}) to {}.",
                published.id,
                published.version,
                published.files,
                published.integrity,
                registry.display()
            ))
        }
        PackageCommand::Keygen { path } => {
            if path.exists() {
                return Err(format!("{} already exists", path.display()));
            }
            let key = packages::generate_key();
            write_private(path, &key)
                .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
            let public = packages::public_key(&key).map_err(|e| e.to_string())?;
            Ok(format!(
                "Wrote a signing key to {}. Keep it private.\nPublic key: {public}",
                path.display()
            ))
        }
        PackageCommand::Trust { key: None, .. } => {
            let keys = load_trusted(data_dir).map_err(|e| e.to_string())?;
            Ok(render_trusted(&keys))
        }
        PackageCommand::Trust {
            key: Some(key),
            name,
        } => {
            let name = name
                .as_deref()
                .filter(|n| !n.trim().is_empty())
                .ok_or("say who the key belongs to with --name")?;
            add_trusted(data_dir, name, key).map_err(|e| e.to_string())?;
            Ok(format!("Trusted {} as {name}.", key.trim()))
        }
    }
}

/// git's `user.name`, if set.
fn git_user() -> Option<String> {
    let out = Command::new("git")
        .args(["config", "user.name"])
        .output()
        .ok()?;
    let name = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !name.is_empty()).then_some(name)
}

/// Writes a private key readable only by its owner.
fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    use std::io::Write;
    options.open(path)?.write_all(bytes)
}

/// The installed packages' store, trusting the keys in the data folder.
fn store(data_dir: &Path, allow_unsigned: bool) -> Result<Store, String> {
    let keys = load_trusted(data_dir).map_err(|e| e.to_string())?;
    Ok(Store::new(&installed_dir(data_dir)).with_trust(Trust {
        keys,
        allow_unsigned,
    }))
}

/// What `verify` found, in one line.
pub fn render_verified(verified: &Verified) -> String {
    let signer = match &verified.signer {
        Some(key) => format!("signed by {} ({})", key.name, key.key),
        None => "unsigned".to_owned(),
    };
    let files = match verified.files {
        1 => "1 file matches".to_owned(),
        n => format!("{n} files match"),
    };
    format!(
        "{} {}: integrity ok, {files}, {signer}",
        verified.id, verified.version
    )
}

/// One line per trusted key.
pub fn render_trusted(keys: &[TrustedKey]) -> String {
    if keys.is_empty() {
        return "No keys are trusted. Trust one with `ingenious trust <key> --name <publisher>`."
            .to_owned();
    }
    keys.iter()
        .map(|k| format!("{}  {}", k.key, k.name))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Splits `id@range` into the package and its range; `*` when no range is
/// given. A leading `@` belongs to a scoped name.
pub fn parse_spec(spec: &str) -> Result<(&str, VersionReq), String> {
    let split = spec
        .char_indices()
        .skip(1)
        .filter(|(_, c)| *c == '@')
        .map(|(i, _)| i)
        .last();
    match split {
        None => Ok((spec, VersionReq::STAR)),
        Some(at) => {
            let range = &spec[at + 1..];
            let req = VersionReq::parse(range)
                .map_err(|e| format!("`{range}` is not a version range: {e}"))?;
            Ok((&spec[..at], req))
        }
    }
}

/// One line per change, or `nothing` when there were none.
pub fn render_changes(changes: &[Change], nothing: &str) -> String {
    if changes.is_empty() {
        return nothing.to_owned();
    }
    changes
        .iter()
        .map(|change| match change {
            Change::Added { id, version } => format!("added    {id} {version}"),
            Change::Updated { id, from, to } => format!("updated  {id} {from} -> {to}"),
            Change::Removed { id, version } => format!("removed  {id} {version}"),
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Opens the registry `source` names, fetching a git one first.
fn open(source: &Source, data_dir: &Path) -> Result<Registry, String> {
    let named = source
        .registry
        .clone()
        .or_else(|| std::env::var(REGISTRY_ENV).ok())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("no registry: pass --registry or set {REGISTRY_ENV}"))?;
    open_named(&named, data_dir)
}

/// Opens the registry at `named`, a folder or a git URL fetched first.
pub(crate) fn open_named(named: &str, data_dir: &Path) -> Result<Registry, String> {
    let root = if is_git_url(named) {
        fetch(named, &data_dir.join("registries"))?
    } else {
        PathBuf::from(named)
    };
    Registry::open(&root).map_err(|e| e.to_string())
}

/// Whether `source` names a git repository rather than a folder.
pub fn is_git_url(source: &str) -> bool {
    source.contains("://") || source.starts_with("git@")
}

/// Clones the registry at `url` into `cache`, or brings an earlier clone
/// up to date, and returns its folder. A failed update keeps the clone as
/// it was, with a warning.
fn fetch(url: &str, cache: &Path) -> Result<PathBuf, String> {
    let folder: String = url
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    let dir = cache.join(folder);
    if dir.join(".git").is_dir() {
        if let Err(why) = git(&dir, &["pull", "--ff-only", "--quiet"]) {
            eprintln!("warning: cannot update the registry, using the copy from before: {why}");
        }
        return Ok(dir);
    }
    std::fs::create_dir_all(cache).map_err(|e| format!("cannot make {}: {e}", cache.display()))?;
    let target = dir.to_string_lossy().into_owned();
    git(
        cache,
        &["clone", "--quiet", "--depth", "1", "--", url, &target],
    )?;
    Ok(dir)
}

fn git(dir: &Path, args: &[&str]) -> Result<(), String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("cannot run git: {e}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_owned())
    }
}

/// One line per package: id, newest version and description.
pub fn render_search(found: &[Summary]) -> String {
    if found.is_empty() {
        return "No packages match.".to_owned();
    }
    let width = found.iter().map(|s| s.id.len()).max().unwrap_or(0);
    let version = found
        .iter()
        .map(|s| s.latest.to_string().len())
        .max()
        .unwrap_or(0);
    found
        .iter()
        .map(|s| {
            format!(
                "{:width$}  {:version$}  {}",
                s.id,
                s.latest.to_string(),
                s.description
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// The package, then each version with its permissions and dependencies.
pub fn render_info(info: &PackageInfo) -> String {
    let mut out = format!("{} ({})\n{}\n", info.name, info.id, info.description);
    for manifest in &info.versions {
        out.push_str(&format!("\n{}\n", manifest.version));
        out.push_str(&format!(
            "  permissions: {}\n",
            words(&manifest.permissions)
        ));
        let deps: Vec<String> = manifest
            .dependencies
            .iter()
            .map(|(id, req)| format!("{id} {req}"))
            .collect();
        out.push_str(&format!("  dependencies: {}\n", words(&deps)));
    }
    out.trim_end().to_owned()
}

/// One line per installed package: id and version.
pub fn render_list(found: &[Manifest]) -> String {
    if found.is_empty() {
        return "No packages are installed.".to_owned();
    }
    let width = found.iter().map(|m| m.id.len()).max().unwrap_or(0);
    found
        .iter()
        .map(|m| format!("{:width$}  {}", m.id, m.version))
        .collect::<Vec<_>>()
        .join("\n")
}

fn words(items: &[String]) -> String {
    if items.is_empty() {
        "none".to_owned()
    } else {
        items.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cli-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, value: serde_json::Value) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, value.to_string()).unwrap();
    }

    fn manifest(id: &str, version: &str, deps: serde_json::Value) -> serde_json::Value {
        json!({
            "name": format!("@ingenious/{}", id.rsplit('.').next().unwrap()),
            "id": id,
            "version": version,
            "description": "Dot matrix loaders",
            "author": "Ingenious",
            "license": "Apache-2.0",
            "capabilities": ["ui"],
            "permissions": ["network", "fs.read"],
            "dependencies": deps,
            "entrypoints": { "main": "dist/index.js" },
            "compatibility": { "ingenious": ">=2.0.0, <3.0.0" },
            "integrity": "sha256-47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU="
        })
    }

    /// A registry with dot-matrix 1.0.0 and 1.1.0, which needs core ^2.
    fn registry(name: &str) -> PathBuf {
        let root = folder(name);
        write(
            &root.join("index.json"),
            json!({ "format": 1, "packages": [{
                "id": "dev.ingenious.dot-matrix",
                "name": "@ingenious/dot-matrix",
                "description": "Dot matrix loaders",
                "versions": ["1.0.0", "1.1.0"]
            }]}),
        );
        for (version, deps) in [
            ("1.0.0", json!({})),
            ("1.1.0", json!({ "dev.ingenious.core": "^2" })),
        ] {
            write(
                &root.join(format!(
                    "packages/dev.ingenious.dot-matrix/{version}/ingenious.package.json"
                )),
                manifest("dev.ingenious.dot-matrix", version, deps),
            );
        }
        root
    }

    fn source(registry: &Path) -> Source {
        Source {
            registry: Some(registry.to_string_lossy().into_owned()),
        }
    }

    #[test]
    fn search_lists_matches_with_version_and_description() {
        let root = registry("search");
        let data = folder("search-data");
        let out = run(
            &PackageCommand::Search {
                text: Some("matrix".into()),
                source: source(&root),
            },
            &data,
        )
        .unwrap();
        assert_eq!(out, "dev.ingenious.dot-matrix  1.1.0  Dot matrix loaders");
        let none = run(
            &PackageCommand::Search {
                text: Some("zzz".into()),
                source: source(&root),
            },
            &data,
        )
        .unwrap();
        assert_eq!(none, "No packages match.");
    }

    #[test]
    fn info_shows_versions_permissions_and_dependencies() {
        let root = registry("info");
        let out = run(
            &PackageCommand::Info {
                package: "@ingenious/dot-matrix".into(),
                source: source(&root),
            },
            &folder("info-data"),
        )
        .unwrap();
        assert_eq!(
            out,
            "@ingenious/dot-matrix (dev.ingenious.dot-matrix)\nDot matrix loaders\n\n\
             1.1.0\n  permissions: network, fs.read\n  dependencies: dev.ingenious.core ^2\n\n\
             1.0.0\n  permissions: network, fs.read\n  dependencies: none"
        );
        let missing = run(
            &PackageCommand::Info {
                package: "dev.nobody.here".into(),
                source: source(&root),
            },
            &folder("info-data"),
        );
        assert!(missing.unwrap_err().contains("no package"));
    }

    #[test]
    fn list_shows_the_installed_packages() {
        let data = folder("list-data");
        assert_eq!(
            run(&PackageCommand::List, &data).unwrap(),
            "No packages are installed."
        );
        write(
            &installed_dir(&data).join("dot-matrix/ingenious.package.json"),
            manifest("dev.ingenious.dot-matrix", "1.0.0", json!({})),
        );
        assert_eq!(
            run(&PackageCommand::List, &data).unwrap(),
            "dev.ingenious.dot-matrix  1.0.0"
        );
    }

    /// Publishes a real archive for `version` of dot-matrix in `root`,
    /// with the manifest's integrity set to match.
    fn publish_archive(root: &Path, version: &str) {
        let gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        let mut builder = tar::Builder::new(gz);
        let text = format!("export const v = '{version}';");
        let mut header = tar::Header::new_gnu();
        header.set_size(text.len() as u64);
        header.set_mode(0o644);
        header.set_cksum();
        builder
            .append_data(&mut header, "dist/index.js", text.as_bytes())
            .unwrap();
        let bytes = builder.into_inner().unwrap().finish().unwrap();
        let dir = root.join(format!("packages/dev.ingenious.dot-matrix/{version}"));
        std::fs::write(dir.join("package.tar.gz"), &bytes).unwrap();
        let mut m = manifest("dev.ingenious.dot-matrix", version, json!({}));
        m["integrity"] = json!(packages::digest("sha256-", &bytes).unwrap());
        let text = m.to_string();
        std::fs::write(dir.join("ingenious.package.json"), &text).unwrap();
        let signature = packages::sign(key(), text.as_bytes()).unwrap();
        write(
            &dir.join(packages::SIGNATURE_FILE),
            serde_json::to_value(signature).unwrap(),
        );
    }

    fn key() -> &'static [u8] {
        static KEY: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
        KEY.get_or_init(packages::generate_key)
    }

    #[test]
    fn install_update_and_remove_from_the_command_line() {
        let root = registry("manage");
        publish_archive(&root, "1.0.0");
        publish_archive(&root, "1.1.0");
        let data = folder("manage-data");
        let install = |package: &str| {
            run(
                &PackageCommand::Install {
                    package: package.into(),
                    source: source(&root),
                    allow_unsigned: false,
                },
                &data,
            )
        };
        let public = packages::public_key(key()).unwrap();
        assert!(install("dev.ingenious.dot-matrix")
            .unwrap_err()
            .contains("signed by a key you have not trusted"));
        let trust = |key: Option<&str>, name: Option<&str>| {
            run(
                &PackageCommand::Trust {
                    key: key.map(str::to_owned),
                    name: name.map(str::to_owned),
                },
                &data,
            )
        };
        assert!(trust(None, None)
            .unwrap()
            .starts_with("No keys are trusted"));
        assert!(trust(Some(&public), None).unwrap_err().contains("--name"));
        assert_eq!(
            trust(Some(&public), Some("Ingenious")).unwrap(),
            format!("Trusted {public} as Ingenious.")
        );
        assert_eq!(trust(None, None).unwrap(), format!("{public}  Ingenious"));
        assert_eq!(
            install("@ingenious/dot-matrix@=1.0.0").unwrap(),
            "added    dev.ingenious.dot-matrix 1.0.0"
        );
        assert_eq!(
            install("dev.ingenious.dot-matrix@=1.0.0").unwrap(),
            "dev.ingenious.dot-matrix is already installed."
        );
        assert!(install("dev.ingenious.dot-matrix@one")
            .unwrap_err()
            .contains("is not a version range"));
        let update = PackageCommand::Update {
            package: None,
            source: source(&root),
            allow_unsigned: false,
        };
        assert_eq!(
            run(&update, &data).unwrap(),
            "updated  dev.ingenious.dot-matrix 1.0.0 -> 1.1.0"
        );
        assert_eq!(run(&update, &data).unwrap(), "Everything is up to date.");
        assert_eq!(
            run(&PackageCommand::List, &data).unwrap(),
            "dev.ingenious.dot-matrix  1.1.0"
        );
        let verify = PackageCommand::Verify {
            package: "dev.ingenious.dot-matrix".into(),
        };
        assert_eq!(
            run(&verify, &data).unwrap(),
            format!("dev.ingenious.dot-matrix 1.1.0: integrity ok, 1 file matches, signed by Ingenious ({public})")
        );
        let remove = PackageCommand::Remove {
            package: "dev.ingenious.dot-matrix".into(),
        };
        assert_eq!(
            run(&remove, &data).unwrap(),
            "removed  dev.ingenious.dot-matrix 1.1.0"
        );
        assert!(run(&remove, &data)
            .unwrap_err()
            .contains("is not installed"));
    }

    #[test]
    fn init_lint_keygen_and_publish_from_the_command_line() {
        let work = folder("author-work");
        let dir = work.join("hello");
        let init = PackageCommand::Init {
            name: "@me/hello".into(),
            kind: "skill".into(),
            id: Some("dev.me.hello".into()),
            author: Some("Ana".into()),
            dir: Some(dir.clone()),
        };
        assert!(run(&init, &work).unwrap().starts_with("Started @me/hello"));
        let lint = PackageCommand::Lint { dir: dir.clone() };
        assert_eq!(run(&lint, &work).unwrap(), "No problems found.");

        let key = work.join("signing.key");
        let made = run(&PackageCommand::Keygen { path: key.clone() }, &work).unwrap();
        assert!(made.contains("Public key: "));
        assert!(run(&PackageCommand::Keygen { path: key.clone() }, &work)
            .unwrap_err()
            .contains("already exists"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&key).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }

        let registry = work.join("registry");
        let publish = PackageCommand::Publish {
            dir: dir.clone(),
            registry: registry.clone(),
            key: Some(key),
        };
        let out = run(&publish, &work).unwrap();
        assert!(
            out.starts_with("Published dev.me.hello 0.1.0 (2 files, sha256-"),
            "{out}"
        );
        assert!(out.contains(", signed)"), "{out}");
        assert!(run(&publish, &work)
            .unwrap_err()
            .contains("already published"));

        std::fs::remove_file(dir.join("SKILL.md")).unwrap();
        let err = run(&lint, &work).unwrap_err();
        assert!(err.starts_with("1 problem:\nentrypoints.main"), "{err}");
    }

    #[test]
    fn add_copies_a_pattern_and_names_each_file() {
        let data = folder("add-data");
        let package = installed_dir(&data).join("dev.ingenious.ai-elements");
        let mut m = manifest("dev.ingenious.ai-elements", "1.0.0", json!({}));
        m["patterns"] = json!({ "dot-matrix": ["src/dot_matrix.rs"] });
        write(&package.join("ingenious.package.json"), m);
        std::fs::create_dir_all(package.join("src")).unwrap();
        std::fs::write(
            package.join("src/dot_matrix.rs"),
            "// Copyright 2026 Ingenious\n",
        )
        .unwrap();
        let project = folder("add-project");
        let add = |force| PackageCommand::Add {
            spec: "ai-elements/dot-matrix".into(),
            dir: project.clone(),
            force,
        };
        assert_eq!(
            run(&add(false), &data).unwrap(),
            "Copied @ingenious/ai-elements 1.0.0 pattern `dot-matrix`:\n  src/dot_matrix.rs"
        );
        // The same file again is not in the way; one changed since is.
        run(&add(false), &data).unwrap();
        std::fs::write(project.join("src/dot_matrix.rs"), "// mine\n").unwrap();
        assert!(run(&add(false), &data)
            .unwrap_err()
            .contains("already exists in the project; add --force"));
        assert!(run(&add(true), &data)
            .unwrap()
            .ends_with("src/dot_matrix.rs (replaced)"));
    }

    #[test]
    fn a_spec_splits_at_the_last_at_sign() {
        assert_eq!(parse_spec("a.b").unwrap(), ("a.b", VersionReq::STAR));
        assert_eq!(parse_spec("@scope/x").unwrap().0, "@scope/x");
        let (name, req) = parse_spec("@scope/x@^1.2").unwrap();
        assert_eq!((name, req.to_string()), ("@scope/x", "^1.2".to_owned()));
    }

    #[test]
    fn a_git_registry_is_cloned_then_updated() {
        let root = registry("git");
        let commit = |args: &[&str]| {
            let ok = Command::new("git")
                .args([
                    "-c",
                    "user.name=t",
                    "-c",
                    "user.email=t@t",
                    "-c",
                    "commit.gpgsign=false",
                ])
                .args(args)
                .current_dir(&root)
                .status()
                .unwrap()
                .success();
            assert!(ok, "{args:?}");
        };
        commit(&["init", "--quiet"]);
        commit(&["add", "."]);
        commit(&["commit", "--quiet", "-m", "Registry"]);
        let url = format!("file://{}", root.display());
        assert!(is_git_url(&url));
        assert!(!is_git_url("/srv/registry"));
        let data = folder("git-data");
        let search = PackageCommand::Search {
            text: None,
            source: Source {
                registry: Some(url),
            },
        };
        assert!(run(&search, &data).unwrap().contains("1.1.0"));
        // A new version published upstream shows on the next use.
        write(
            &root.join("index.json"),
            json!({ "format": 1, "packages": [{
                "id": "dev.ingenious.dot-matrix",
                "name": "@ingenious/dot-matrix",
                "description": "Dot matrix loaders",
                "versions": ["1.0.0", "1.1.0", "1.2.0"]
            }]}),
        );
        commit(&["commit", "--quiet", "-am", "Publish 1.2.0"]);
        assert!(run(&search, &data).unwrap().contains("1.2.0"));
    }

    #[test]
    fn without_a_registry_it_says_how_to_name_one() {
        if std::env::var_os(REGISTRY_ENV).is_some() {
            return;
        }
        let out = run(
            &PackageCommand::Search {
                text: None,
                source: Source { registry: None },
            },
            &folder("none-data"),
        );
        assert!(out.unwrap_err().contains("--registry"));
    }
}
