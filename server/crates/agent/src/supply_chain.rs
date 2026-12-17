//! A check of the packages an install command would add, made before the
//! command runs. It reads the command, names the npm, crates.io and PyPI
//! packages it installs, and flags each one that is on the local list of
//! known-malicious packages, looks like a misspelling of a widely used
//! one, or (from `package-lock.json`) runs an install script. Any flag
//! turns the command into an approval card, in every approval mode.
//!
//! Both lists ship with the app (`supply_chain/*.txt`), so the check
//! works offline and never sends a package name anywhere.

use std::collections::HashSet;
use std::path::Path;
use std::sync::OnceLock;

use api_types::{PackageConcern, PackageEcosystem, PackageWarning};

const FLAGGED: &str = include_str!("supply_chain/flagged.txt");
const POPULAR: &str = include_str!("supply_chain/popular.txt");

/// The most install-script names one bare `npm install` warns about.
const SCRIPT_NAMES: usize = 5;

/// One install the command asks for: the tool's ecosystem and the
/// packages it names (none for a bare `npm install`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Install {
    pub ecosystem: PackageEcosystem,
    pub packages: Vec<String>,
}

/// The installs in a shell command, in the order they appear.
pub fn installs(command: &str) -> Vec<Install> {
    segments(command)
        .iter()
        .filter_map(|words| install(words))
        .collect()
}

/// The warnings for a command run in `root`. Empty when the command
/// installs nothing or nothing it installs is flagged.
pub fn warnings(command: &str, root: &Path) -> Vec<PackageWarning> {
    let installs = installs(command);
    if installs.is_empty() {
        return Vec::new();
    }
    let mut lock = None;
    let mut out: Vec<PackageWarning> = Vec::new();
    let mut push = |warning: PackageWarning| {
        if !out.contains(&warning) {
            out.push(warning);
        }
    };
    for install in &installs {
        let npm = install.ecosystem == PackageEcosystem::Npm;
        if npm && lock.is_none() {
            lock = Some(scripted(root));
        }
        let scripts = lock.as_ref().filter(|_| npm);
        if install.packages.is_empty() {
            // A bare install runs whatever the lockfile pins.
            let Some(scripts) = scripts else { continue };
            let mut names: Vec<&String> = scripts.iter().collect();
            names.sort();
            for name in names.into_iter().take(SCRIPT_NAMES) {
                push(warning(
                    install.ecosystem,
                    name,
                    PackageConcern::InstallScript,
                ));
            }
            continue;
        }
        for package in &install.packages {
            for concern in concerns(install.ecosystem, package) {
                push(warning(install.ecosystem, package, concern));
            }
            if scripts.is_some_and(|s| s.contains(package)) {
                push(warning(
                    install.ecosystem,
                    package,
                    PackageConcern::InstallScript,
                ));
            }
        }
    }
    out
}

fn warning(ecosystem: PackageEcosystem, package: &str, concern: PackageConcern) -> PackageWarning {
    PackageWarning {
        ecosystem,
        package: package.to_string(),
        concern,
    }
}

/// What the local lists say about one package: flagged, or close to a
/// widely used name it is not.
fn concerns(ecosystem: PackageEcosystem, package: &str) -> Vec<PackageConcern> {
    let lists = lists();
    let key = (ecosystem, normal(ecosystem, package));
    if lists.flagged.contains(&key) {
        return vec![PackageConcern::Flagged];
    }
    if lists.popular.contains(&key) {
        return Vec::new();
    }
    let mut near: Vec<&String> = lists
        .popular
        .iter()
        .filter(|(e, name)| *e == ecosystem && looks_like(&key.1, name))
        .map(|(_, name)| name)
        .collect();
    near.sort();
    near.into_iter()
        .take(1)
        .map(|popular| PackageConcern::LooksLike {
            popular: popular.clone(),
        })
        .collect()
}

/// Whether `name` could be a slip for `popular`: the same once
/// separators are dropped, or one edit (an insertion, deletion,
/// substitution or swap of neighbours) away. Short names are left alone,
/// since nearly every short name is one edit from another.
fn looks_like(name: &str, popular: &str) -> bool {
    if name == popular {
        return false;
    }
    let bare = |s: &str| -> String { s.chars().filter(|c| !"-_.".contains(*c)).collect() };
    if bare(name) == bare(popular) {
        return true;
    }
    name.chars().count() >= 4 && popular.chars().count() >= 5 && one_edit(name, popular)
}

fn one_edit(a: &str, b: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    match a.len().abs_diff(b.len()) {
        0 => {
            let diff: Vec<usize> = (0..a.len()).filter(|&i| a[i] != b[i]).collect();
            match diff.as_slice() {
                [_] => true,
                [i, j] => *j == i + 1 && a[*i] == b[*j] && a[*j] == b[*i],
                _ => false,
            }
        }
        1 => {
            let (short, long) = if a.len() < b.len() {
                (&a, &b)
            } else {
                (&b, &a)
            };
            let start = short
                .iter()
                .zip(long.iter())
                .take_while(|(x, y)| x == y)
                .count();
            short[start..] == long[start + 1..]
        }
        _ => false,
    }
}

struct Lists {
    flagged: HashSet<(PackageEcosystem, String)>,
    popular: HashSet<(PackageEcosystem, String)>,
}

fn lists() -> &'static Lists {
    static LISTS: OnceLock<Lists> = OnceLock::new();
    LISTS.get_or_init(|| Lists {
        flagged: parse_list(FLAGGED),
        popular: parse_list(POPULAR),
    })
}

fn parse_list(text: &str) -> HashSet<(PackageEcosystem, String)> {
    text.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .filter_map(|line| {
            let (ecosystem, name) = line.split_once(' ')?;
            let ecosystem = match ecosystem {
                "npm" => PackageEcosystem::Npm,
                "cargo" => PackageEcosystem::Cargo,
                "pypi" => PackageEcosystem::Pypi,
                _ => return None,
            };
            Some((ecosystem, normal(ecosystem, name.trim())))
        })
        .collect()
}

/// A package name as the registry compares it: lowercased, with `-` and
/// `_` the same for crates.io, and runs of `-`, `_` and `.` made one `-`
/// for PyPI (PEP 503).
fn normal(ecosystem: PackageEcosystem, name: &str) -> String {
    let lower = name.to_lowercase();
    match ecosystem {
        PackageEcosystem::Pypi => {
            let mut out = String::new();
            for c in lower.chars() {
                if "-_.".contains(c) {
                    if !out.ends_with('-') {
                        out.push('-');
                    }
                } else {
                    out.push(c);
                }
            }
            out
        }
        // crates.io treats `-` and `_` as the same character.
        PackageEcosystem::Cargo => lower.replace('-', "_"),
        PackageEcosystem::Npm => lower,
    }
}

/// The npm packages in the project's `package-lock.json` that run an
/// install script. Empty when there is no lockfile or it can't be read.
fn scripted(root: &Path) -> HashSet<String> {
    let Ok(text) = std::fs::read_to_string(root.join("package-lock.json")) else {
        return HashSet::new();
    };
    let Ok(lock) = serde_json::from_str::<serde_json::Value>(&text) else {
        return HashSet::new();
    };
    let Some(packages) = lock["packages"].as_object() else {
        return HashSet::new();
    };
    packages
        .iter()
        .filter(|(_, entry)| entry["hasInstallScript"].as_bool() == Some(true))
        .filter_map(|(path, _)| {
            let name = path.rsplit_once("node_modules/")?.1;
            (!name.is_empty()).then(|| normal(PackageEcosystem::Npm, name))
        })
        .collect()
}

/// The command split into simple commands (at `;`, `&&`, `||`, `|`, `&`
/// and newlines), each as its words with quotes removed. Text inside
/// quotes stays in one word.
fn segments(command: &str) -> Vec<Vec<String>> {
    let mut all = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = command.chars().peekable();
    let end_word = |words: &mut Vec<String>, word: &mut String, in_word: &mut bool| {
        if *in_word {
            words.push(std::mem::take(word));
            *in_word = false;
        }
    };
    while let Some(c) = chars.next() {
        if let Some(q) = quote {
            if c == q {
                quote = None;
            } else if c == '\\' && q == '"' {
                if let Some(next) = chars.next() {
                    word.push(next);
                }
            } else {
                word.push(c);
            }
            continue;
        }
        match c {
            '\'' | '"' => {
                quote = Some(c);
                in_word = true;
            }
            '\\' => {
                if let Some(next) = chars.next() {
                    if next != '\n' {
                        word.push(next);
                        in_word = true;
                    }
                }
            }
            ';' | '&' | '|' | '\n' | '(' | ')' => {
                end_word(&mut words, &mut word, &mut in_word);
                if !words.is_empty() {
                    all.push(std::mem::take(&mut words));
                }
            }
            c if c.is_whitespace() => end_word(&mut words, &mut word, &mut in_word),
            c => {
                word.push(c);
                in_word = true;
            }
        }
    }
    end_word(&mut words, &mut word, &mut in_word);
    if !words.is_empty() {
        all.push(words);
    }
    all
}

/// The install one simple command asks for, if it is one.
fn install(words: &[String]) -> Option<Install> {
    // Leading variable assignments and wrappers don't change what runs.
    let mut rest = words;
    while let Some((first, tail)) = rest.split_first() {
        let assignment = first.split_once('=').is_some_and(|(name, _)| {
            !name.is_empty() && !name.contains('/') && !name.starts_with('-')
        });
        if assignment || matches!(first.as_str(), "sudo" | "env" | "command" | "exec" | "time") {
            rest = tail;
        } else {
            break;
        }
    }
    let program = rest.first()?.rsplit('/').next()?.to_string();
    let arg = |i: usize| rest.get(i).map(String::as_str);
    let (ecosystem, args) = match (program.as_str(), arg(1), arg(2), arg(3)) {
        ("npm", Some("install" | "i" | "add" | "isntall" | "in" | "ci"), ..) => {
            (PackageEcosystem::Npm, &rest[2..])
        }
        ("pnpm", Some("add" | "install" | "i"), ..)
        | ("yarn", Some("add" | "install"), ..)
        | ("bun", Some("add" | "install" | "i"), ..) => (PackageEcosystem::Npm, &rest[2..]),
        ("cargo", Some("add" | "install"), ..) => (PackageEcosystem::Cargo, &rest[2..]),
        ("pip" | "pip3" | "pipx", Some("install"), ..)
        | ("uv" | "poetry" | "pdm" | "rye", Some("add"), ..) => {
            (PackageEcosystem::Pypi, &rest[2..])
        }
        ("uv", Some("pip"), Some("install"), _) => (PackageEcosystem::Pypi, &rest[3..]),
        (python, Some("-m"), Some("pip" | "pip3"), Some("install"))
            if python.starts_with("python") =>
        {
            (PackageEcosystem::Pypi, &rest[4..])
        }
        _ => return None,
    };
    let takes_value: &[&str] = match ecosystem {
        PackageEcosystem::Npm => &[
            "--registry",
            "--prefix",
            "--tag",
            "--workspace",
            "-w",
            "--filter",
            "--cache",
        ],
        PackageEcosystem::Cargo => &[
            "--features",
            "-F",
            "--version",
            "--vers",
            "--git",
            "--path",
            "--branch",
            "--tag",
            "--rev",
            "--root",
            "--registry",
            "--index",
            "--target",
            "--rename",
            "-p",
            "--package",
            "--manifest-path",
            "--profile",
            "--bin",
            "--example",
        ],
        PackageEcosystem::Pypi => &[
            "-r",
            "--requirement",
            "-c",
            "--constraint",
            "-e",
            "--editable",
            "-i",
            "--index-url",
            "--extra-index-url",
            "-t",
            "--target",
            "--prefix",
            "--root",
            "-f",
            "--find-links",
            "--python",
            "-p",
            "--group",
            "-G",
            "--source",
            "--optional",
            "--extra",
        ],
    };
    let mut packages = Vec::new();
    let mut skip = false;
    for word in args {
        if skip {
            skip = false;
            continue;
        }
        if word.starts_with('-') {
            skip = !word.contains('=') && takes_value.contains(&word.as_str());
            continue;
        }
        if let Some(name) = package_name(ecosystem, word) {
            if !packages.contains(&name) {
                packages.push(name);
            }
        }
    }
    Some(Install {
        ecosystem,
        packages,
    })
}

/// The registry name in one install argument, or None for a path, URL,
/// archive or alias, which no list can vouch for.
fn package_name(ecosystem: PackageEcosystem, spec: &str) -> Option<String> {
    let local = spec.starts_with(['.', '/', '~'])
        || spec.contains("://")
        || spec.contains(':')
        || [".whl", ".tgz", ".tar.gz", ".zip", ".crate"]
            .iter()
            .any(|ext| spec.ends_with(ext));
    if local || spec.is_empty() {
        return None;
    }
    let name = match ecosystem {
        // `@scope/name@1.2.3`: the version follows the last `@` that isn't
        // the scope's.
        PackageEcosystem::Npm => match spec.get(1..).and_then(|rest| rest.rfind('@')) {
            Some(i) => &spec[..i + 1],
            None => spec,
        },
        PackageEcosystem::Cargo => spec.split('@').next().unwrap_or(spec),
        // `name[extra]>=1.0; marker`
        PackageEcosystem::Pypi => {
            let end = spec
                .find(|c: char| "[=<>!~;@ ".contains(c))
                .unwrap_or(spec.len());
            &spec[..end]
        }
    };
    let name = name.trim();
    (!name.is_empty()).then(|| normal(ecosystem, name))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(command: &str) -> Vec<(PackageEcosystem, Vec<String>)> {
        installs(command)
            .into_iter()
            .map(|i| (i.ecosystem, i.packages))
            .collect()
    }

    #[test]
    fn install_commands_name_their_packages() {
        use PackageEcosystem::*;
        let s = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            names("cd web && npm install --save-dev @types/node@20 react lodash@^4"),
            vec![(Npm, s(&["@types/node", "react", "lodash"]))]
        );
        assert_eq!(
            names("FOO=1 sudo pip install -r req.txt 'Requests[socks]>=2' Django==5.0"),
            vec![(Pypi, s(&["requests", "django"]))]
        );
        assert_eq!(
            names("python3 -m pip install ./wheel.whl numpy; uv pip install Typing_Extensions"),
            vec![(Pypi, s(&["numpy"])), (Pypi, s(&["typing-extensions"]))]
        );
        assert_eq!(
            names("cargo add serde@1 --features derive tokio -F full && cargo build"),
            vec![(Cargo, s(&["serde", "tokio"]))]
        );
        assert_eq!(names("npm ci"), vec![(Npm, Vec::new())]);
        assert_eq!(
            names("yarn add git+https://x/y.git npm:react@18"),
            vec![(Npm, Vec::new())]
        );
        assert!(names("npm run build && cargo test && pip list").is_empty());
        assert!(names("echo 'npm install evil'").is_empty());
    }

    #[test]
    fn flagged_and_look_alike_packages_are_named() {
        let root = Path::new("/nonexistent-ingenious-root");
        let concern = |command: &str| -> Vec<(String, PackageConcern)> {
            warnings(command, root)
                .into_iter()
                .map(|w| (w.package, w.concern))
                .collect()
        };
        assert_eq!(
            concern("npm i crossenv"),
            vec![("crossenv".into(), PackageConcern::Flagged)]
        );
        assert_eq!(
            concern("npm install axois react"),
            vec![(
                "axois".into(),
                PackageConcern::LooksLike {
                    popular: "axios".into()
                }
            )]
        );
        assert_eq!(
            concern("pip install python_dateutil reqeusts"),
            vec![(
                "reqeusts".into(),
                PackageConcern::LooksLike {
                    popular: "requests".into()
                }
            )]
        );
        assert_eq!(
            concern("cargo add tokioo serde-json"),
            vec![(
                "tokioo".into(),
                PackageConcern::LooksLike {
                    popular: "tokio".into()
                }
            )]
        );
        assert_eq!(
            concern("cargo add rustdecimal")[0].1,
            PackageConcern::Flagged
        );
        assert!(concern("npm install preact express zod my-own-tool").is_empty());
        assert!(concern("ls && cat README.md").is_empty());
    }

    #[test]
    fn install_scripts_come_from_the_lockfile() {
        let dir = std::env::temp_dir().join(format!("ig-supply-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("package-lock.json"),
            r#"{"packages": {
                "": {"name": "app"},
                "node_modules/esbuild": {"hasInstallScript": true},
                "node_modules/a/node_modules/@scope/native": {"hasInstallScript": true},
                "node_modules/react": {}
            }}"#,
        )
        .unwrap();
        let named = |command: &str| -> Vec<(String, PackageConcern)> {
            warnings(command, &dir)
                .into_iter()
                .map(|w| (w.package, w.concern))
                .collect()
        };
        assert_eq!(
            named("npm install esbuild react"),
            vec![("esbuild".into(), PackageConcern::InstallScript)]
        );
        assert_eq!(
            named("npm ci"),
            vec![
                ("@scope/native".into(), PackageConcern::InstallScript),
                ("esbuild".into(), PackageConcern::InstallScript),
            ]
        );
        assert!(named("pip install esbuild").is_empty());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn one_edit_covers_slips_and_nothing_further() {
        assert!(one_edit("lodahs", "lodash"));
        assert!(one_edit("lodas", "lodash"));
        assert!(one_edit("llodash", "lodash"));
        assert!(one_edit("lodasb", "lodash"));
        assert!(!one_edit("ldoahs", "lodash"));
        assert!(!looks_like("vue", "vuex"));
        assert!(looks_like("cross_env", "cross-env"));
    }
}
