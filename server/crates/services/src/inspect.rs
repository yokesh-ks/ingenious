//! Read-only viewers for the workbench (PRD 2.0 §8.4, #512): `.env` files
//! with their values hidden until asked for, SQLite and Postgres tables, and
//! the running containers. Nothing here writes: SQLite opens read-only,
//! Postgres runs in a read-only transaction, and Docker is only listed.

use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use api_types::{
    ContainerInfo, ContainerStatus, DbRows, DbTable, EnvEntry, EnvFile, EnvValue, InspectTargets,
};
use sqlx::sqlite::{SqliteConnectOptions, SqliteRow};
use sqlx::{Column, ConnectOptions, Connection, Row, TypeInfo, ValueRef};
use tokio::process::Command;

/// Rows on one page of a table.
pub const PAGE: u32 = 50;
/// The longest a shown value gets, in characters.
pub const MAX_CELL: usize = 500;
/// How deep below the folder the viewers look for files.
const MAX_DEPTH: usize = 3;
/// How many entries the search reads at most.
const MAX_SCANNED: usize = 20_000;
/// Folders never searched: tools' output and dependencies.
const SKIPPED: [&str; 9] = [
    ".git",
    "node_modules",
    "target",
    "dist",
    "build",
    ".venv",
    "venv",
    "vendor",
    "__pycache__",
];
const COMMAND_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Debug, thiserror::Error)]
pub enum InspectError {
    #[error("{0}")]
    Invalid(String),
    #[error("that file isn't in this folder")]
    NotFound,
    #[error("psql isn't installed, so Postgres can't be read here")]
    PsqlMissing,
    #[error("Postgres said: {0}")]
    Postgres(String),
    #[error("the database can't be read: {0}")]
    Database(String),
}

fn invalid(text: impl Into<String>) -> InspectError {
    InspectError::Invalid(text.into())
}

/// Whether `name` is a `.env` file's name: `.env` or `.env.<suffix>`.
pub fn is_env_name(name: &str) -> bool {
    name == ".env"
        || name.strip_prefix(".env.").is_some_and(|rest| {
            !rest.is_empty()
                && rest
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
        })
}

/// Whether `name` is a SQLite database's name.
pub fn is_sqlite_name(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    [".db", ".sqlite", ".sqlite3"]
        .iter()
        .any(|ext| lower.ends_with(ext) && lower.len() > ext.len())
}

/// The `.env` files and SQLite databases in `root`, a few folders deep.
pub fn targets(root: &Path) -> InspectTargets {
    let mut found = InspectTargets::default();
    let mut scanned = 0usize;
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    while let Some((dir, prefix, depth)) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            scanned += 1;
            if scanned > MAX_SCANNED {
                break;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = if prefix.is_empty() {
                name.clone()
            } else {
                format!("{prefix}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_dir() {
                if depth < MAX_DEPTH && !SKIPPED.contains(&name.as_str()) {
                    stack.push((entry.path(), path, depth + 1));
                }
            } else if kind.is_file() {
                if is_env_name(&name) {
                    found.env_files.push(path);
                } else if is_sqlite_name(&name) {
                    found.sqlite_files.push(path);
                }
            }
        }
    }
    found.env_files.sort();
    found.sqlite_files.sort();
    found
}

/// The file `rel` names inside `root`, refusing any path that leaves it.
pub fn resolve(root: &Path, rel: &str) -> Result<PathBuf, InspectError> {
    let rel_path = Path::new(rel);
    if rel.is_empty()
        || rel_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
    {
        return Err(InspectError::NotFound);
    }
    let base = root.canonicalize().map_err(|_| InspectError::NotFound)?;
    let full = base
        .join(rel_path)
        .canonicalize()
        .map_err(|_| InspectError::NotFound)?;
    if !full.starts_with(&base) || !full.is_file() {
        return Err(InspectError::NotFound);
    }
    Ok(full)
}

/// A `.env` file's variables as `(key, value)`, in file order. Comments,
/// blank lines and lines without `=` are skipped; `export ` and matching
/// quotes around a value are taken off.
pub fn parse_env(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let line = line.strip_prefix("export ").unwrap_or(line);
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let key = key.trim();
        if key.is_empty() || key.contains(char::is_whitespace) {
            continue;
        }
        let value = value.trim();
        let value = ['"', '\'']
            .iter()
            .find_map(|q| {
                value
                    .strip_prefix(*q)
                    .and_then(|v| v.strip_suffix(*q))
                    .filter(|_| value.len() >= 2)
            })
            .unwrap_or(value);
        out.push((key.to_owned(), value.to_owned()));
    }
    out
}

fn env_path(root: &Path, rel: &str) -> Result<PathBuf, InspectError> {
    let name = Path::new(rel)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !is_env_name(&name) {
        return Err(invalid("only .env files can be opened here"));
    }
    resolve(root, rel)
}

fn read_text(path: &Path) -> Result<String, InspectError> {
    std::fs::read_to_string(path).map_err(|e| InspectError::Database(e.to_string()))
}

/// The `.env` file `rel` in `root`, its values hidden.
pub fn env_file(root: &Path, rel: &str) -> Result<EnvFile, InspectError> {
    let text = read_text(&env_path(root, rel)?)?;
    Ok(EnvFile {
        path: rel.to_owned(),
        entries: parse_env(&text)
            .into_iter()
            .map(|(key, value)| EnvEntry {
                key,
                length: u32::try_from(value.chars().count()).unwrap_or(u32::MAX),
            })
            .collect(),
    })
}

/// One value of the `.env` file `rel`, shown because the user asked.
pub fn env_value(root: &Path, rel: &str, key: &str) -> Result<EnvValue, InspectError> {
    let text = read_text(&env_path(root, rel)?)?;
    parse_env(&text)
        .into_iter()
        .rev()
        .find(|(k, _)| k == key)
        .map(|(key, value)| EnvValue { key, value })
        .ok_or_else(|| invalid(format!("{key} isn't in {rel}")))
}

fn cut(text: String) -> String {
    if text.chars().count() > MAX_CELL {
        let mut short: String = text.chars().take(MAX_CELL).collect();
        short.push('…');
        short
    } else {
        text
    }
}

fn quote(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

fn db_error(err: sqlx::Error) -> InspectError {
    InspectError::Database(err.to_string())
}

async fn open_sqlite(root: &Path, rel: &str) -> Result<sqlx::SqliteConnection, InspectError> {
    let name = Path::new(rel)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !is_sqlite_name(&name) {
        return Err(invalid("only SQLite databases can be opened here"));
    }
    let path = resolve(root, rel)?;
    SqliteConnectOptions::new()
        .filename(path)
        .read_only(true)
        .create_if_missing(false)
        .connect()
        .await
        .map_err(db_error)
}

async fn sqlite_tables_on(conn: &mut sqlx::SqliteConnection) -> Result<Vec<DbTable>, InspectError> {
    let rows: Vec<(String, String)> = sqlx::query_as(
        "SELECT name, type FROM sqlite_master
         WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%'
         ORDER BY name",
    )
    .fetch_all(&mut *conn)
    .await
    .map_err(db_error)?;
    Ok(rows
        .into_iter()
        .map(|(name, kind)| DbTable {
            name,
            view: kind == "view",
        })
        .collect())
}

/// The tables and views of the SQLite database `rel` in `root`.
pub async fn sqlite_tables(root: &Path, rel: &str) -> Result<Vec<DbTable>, InspectError> {
    let mut conn = open_sqlite(root, rel).await?;
    let tables = sqlite_tables_on(&mut conn).await;
    let _ = conn.close().await;
    tables
}

fn cell(row: &SqliteRow, i: usize) -> Option<String> {
    let (null, kind) = {
        let raw = row.try_get_raw(i).ok()?;
        (raw.is_null(), raw.type_info().name().to_owned())
    };
    if null {
        return None;
    }
    let text = match kind.as_str() {
        "INTEGER" => row.try_get_unchecked::<i64, _>(i).ok()?.to_string(),
        "REAL" => row.try_get_unchecked::<f64, _>(i).ok()?.to_string(),
        "BLOB" => format!(
            "<{} bytes>",
            row.try_get_unchecked::<Vec<u8>, _>(i).ok()?.len()
        ),
        _ => row.try_get_unchecked::<String, _>(i).ok()?,
    };
    Some(cut(text))
}

/// A page of rows of `table` in the SQLite database `rel`.
pub async fn sqlite_rows(
    root: &Path,
    rel: &str,
    table: &str,
    offset: u32,
) -> Result<DbRows, InspectError> {
    let mut conn = open_sqlite(root, rel).await?;
    let result = async {
        let known = sqlite_tables_on(&mut conn).await?;
        if !known.iter().any(|t| t.name == table) {
            return Err(invalid(format!("{table} isn't a table in {rel}")));
        }
        let sql = format!(
            "SELECT * FROM {} LIMIT {} OFFSET {offset}",
            quote(table),
            PAGE + 1
        );
        let rows: Vec<SqliteRow> = sqlx::query(&sql)
            .fetch_all(&mut conn)
            .await
            .map_err(db_error)?;
        let columns = match rows.first() {
            Some(first) => first
                .columns()
                .iter()
                .map(|c| c.name().to_owned())
                .collect(),
            None => column_names(&mut conn, table).await?,
        };
        let more = rows.len() > PAGE as usize;
        let rows = rows
            .iter()
            .take(PAGE as usize)
            .map(|row| (0..row.columns().len()).map(|i| cell(row, i)).collect())
            .collect();
        Ok(DbRows {
            table: table.to_owned(),
            columns,
            rows,
            offset,
            more,
        })
    }
    .await;
    let _ = conn.close().await;
    result
}

async fn column_names(
    conn: &mut sqlx::SqliteConnection,
    table: &str,
) -> Result<Vec<String>, InspectError> {
    let rows: Vec<SqliteRow> = sqlx::query(&format!("PRAGMA table_info({})", quote(table)))
        .fetch_all(&mut *conn)
        .await
        .map_err(db_error)?;
    Ok(rows
        .iter()
        .filter_map(|r| r.try_get::<String, _>("name").ok())
        .collect())
}

/// Reads CSV as psql writes it: quoted fields may hold commas, quotes
/// (doubled) and line breaks.
pub fn parse_csv(text: &str) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut row = Vec::new();
    let mut field = String::new();
    let mut quoted = false;
    let mut chars = text.chars().peekable();
    let mut any = false;
    while let Some(c) = chars.next() {
        any = true;
        if quoted {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    field.push('"');
                    chars.next();
                } else {
                    quoted = false;
                }
            } else {
                field.push(c);
            }
            continue;
        }
        match c {
            '"' => quoted = true,
            ',' => row.push(std::mem::take(&mut field)),
            '\r' => {}
            '\n' => {
                row.push(std::mem::take(&mut field));
                rows.push(std::mem::take(&mut row));
                any = false;
            }
            _ => field.push(c),
        }
    }
    if any {
        row.push(field);
        rows.push(row);
    }
    rows
}

/// What psql prints for a SQL NULL, so it can be told apart from ''.
const PG_NULL: &str = "\u{1}NULL\u{1}";

fn check_url(url: &str) -> Result<(), InspectError> {
    let url = url.trim();
    if url.starts_with("postgres://") || url.starts_with("postgresql://") {
        Ok(())
    } else {
        Err(invalid(
            "a Postgres connection starts with postgres:// or postgresql://",
        ))
    }
}

/// The arguments that run `sql` through psql as CSV.
pub fn psql_args(url: &str, sql: &str) -> Vec<String> {
    [
        "-X",
        "-q",
        "--csv",
        "-v",
        "ON_ERROR_STOP=1",
        "-P",
        &format!("null={PG_NULL}"),
        "-d",
        url.trim(),
        "-c",
        sql,
    ]
    .iter()
    .map(|s| (*s).to_owned())
    .collect()
}

async fn run_psql(url: &str, sql: &str) -> Result<Vec<Vec<String>>, InspectError> {
    check_url(url)?;
    let run = Command::new("psql")
        .args(psql_args(url, sql))
        .env("PGOPTIONS", "-c default_transaction_read_only=on")
        .env("PGCONNECT_TIMEOUT", "10")
        .kill_on_drop(true)
        .output();
    let output = match tokio::time::timeout(COMMAND_TIMEOUT, run).await {
        Err(_) => return Err(InspectError::Postgres("it didn't answer in time".into())),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(InspectError::PsqlMissing)
        }
        Ok(Err(e)) => return Err(InspectError::Postgres(e.to_string())),
        Ok(Ok(output)) => output,
    };
    if !output.status.success() {
        let said = String::from_utf8_lossy(&output.stderr);
        let line = said
            .lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("it refused the request")
            .trim_start_matches("psql: ")
            .to_owned();
        return Err(InspectError::Postgres(line));
    }
    Ok(parse_csv(&String::from_utf8_lossy(&output.stdout)))
}

/// The tables and views of the Postgres database at `url`.
pub async fn postgres_tables(url: &str) -> Result<Vec<DbTable>, InspectError> {
    let rows = run_psql(
        url,
        "SELECT table_schema || '.' || table_name, table_type FROM information_schema.tables \
         WHERE table_schema NOT IN ('pg_catalog', 'information_schema') ORDER BY 1",
    )
    .await?;
    Ok(rows
        .into_iter()
        .skip(1)
        .filter_map(|row| {
            let mut cells = row.into_iter();
            let name = cells.next()?;
            let kind = cells.next().unwrap_or_default();
            Some(DbTable {
                name,
                view: kind == "VIEW",
            })
        })
        .collect())
}

/// The SQL that reads a page of `table` (`schema.table`).
pub fn postgres_page_sql(table: &str, offset: u32) -> Result<String, InspectError> {
    let (schema, name) = table
        .split_once('.')
        .ok_or_else(|| invalid("name the table as schema.table"))?;
    Ok(format!(
        "SELECT * FROM {}.{} LIMIT {} OFFSET {offset}",
        quote(schema),
        quote(name),
        PAGE + 1
    ))
}

/// A page of rows of `table` in the Postgres database at `url`.
pub async fn postgres_rows(url: &str, table: &str, offset: u32) -> Result<DbRows, InspectError> {
    let known = postgres_tables(url).await?;
    if !known.iter().any(|t| t.name == table) {
        return Err(invalid(format!("{table} isn't a table in this database")));
    }
    let mut rows = run_psql(url, &postgres_page_sql(table, offset)?)
        .await?
        .into_iter();
    let columns = rows.next().unwrap_or_default();
    let rest: Vec<Vec<String>> = rows.collect();
    let more = rest.len() > PAGE as usize;
    Ok(DbRows {
        table: table.to_owned(),
        columns,
        rows: rest
            .into_iter()
            .take(PAGE as usize)
            .map(|row| {
                row.into_iter()
                    .map(|v| (v != PG_NULL).then(|| cut(v)))
                    .collect()
            })
            .collect(),
        offset,
        more,
    })
}

/// The containers `docker ps --format "{{json .}}"` lists, a JSON object a
/// line.
pub fn parse_containers(text: &str) -> Vec<ContainerInfo> {
    text.lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
        .map(|v| {
            let field = |key: &str| v.get(key).and_then(|x| x.as_str()).unwrap_or("").to_owned();
            ContainerInfo {
                id: field("ID"),
                name: field("Names"),
                image: field("Image"),
                status: field("Status"),
                ports: field("Ports"),
            }
        })
        .collect()
}

/// The running containers, read with `docker ps`. Docker is never started.
pub async fn containers() -> ContainerStatus {
    let run = Command::new("docker")
        .args(["ps", "--format", "{{json .}}"])
        .kill_on_drop(true)
        .output();
    let unavailable = |problem: String| ContainerStatus {
        available: false,
        containers: Vec::new(),
        problem: Some(problem),
    };
    match tokio::time::timeout(COMMAND_TIMEOUT, run).await {
        Err(_) => unavailable("Docker didn't answer in time".into()),
        Ok(Err(e)) if e.kind() == std::io::ErrorKind::NotFound => {
            unavailable("Docker isn't installed".into())
        }
        Ok(Err(e)) => unavailable(e.to_string()),
        Ok(Ok(output)) if !output.status.success() => {
            let said = String::from_utf8_lossy(&output.stderr);
            unavailable(
                said.lines()
                    .find(|l| !l.trim().is_empty())
                    .unwrap_or("Docker isn't running")
                    .to_owned(),
            )
        }
        Ok(Ok(output)) => ContainerStatus {
            available: true,
            containers: parse_containers(&String::from_utf8_lossy(&output.stdout)),
            problem: None,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ig-inspect-{}-{}",
            std::process::id(),
            crate::projects::now_ms()
        ));
        std::fs::create_dir_all(dir.join("app/node_modules")).unwrap();
        dir
    }

    #[test]
    fn env_files_parse_and_hide_their_values() {
        let pairs = parse_env(
            "# comment\nexport API_KEY=\"abc def\"\nEMPTY=\n bad line\nURL='x=y'\nPORT = 80\n",
        );
        assert_eq!(
            pairs,
            vec![
                ("API_KEY".to_owned(), "abc def".to_owned()),
                ("EMPTY".to_owned(), String::new()),
                ("URL".to_owned(), "x=y".to_owned()),
                ("PORT".to_owned(), "80".to_owned()),
            ]
        );
        assert!(is_env_name(".env") && is_env_name(".env.local"));
        assert!(!is_env_name(".envrc") && !is_env_name(".env.") && !is_env_name("env"));
        assert!(is_sqlite_name("data.SQLite3") && !is_sqlite_name(".db"));
    }

    #[tokio::test]
    async fn the_folder_is_searched_and_sqlite_is_read_without_writing() {
        let dir = folder();
        std::fs::write(dir.join(".env"), "SECRET=hunter2\n").unwrap();
        std::fs::write(dir.join("app/.env.local"), "A=1\n").unwrap();
        std::fs::write(dir.join("app/node_modules/.env"), "B=2\n").unwrap();
        let db_path = dir.join("app/data.db");
        let mut conn = SqliteConnectOptions::new()
            .filename(&db_path)
            .create_if_missing(true)
            .connect()
            .await
            .unwrap();
        sqlx::query("CREATE TABLE people (id INTEGER, name TEXT, score REAL, pic BLOB)")
            .execute(&mut conn)
            .await
            .unwrap();
        sqlx::query("INSERT INTO people VALUES (1, 'Ada', 1.5, x'0102'), (2, NULL, NULL, NULL)")
            .execute(&mut conn)
            .await
            .unwrap();
        conn.close().await.unwrap();

        let found = targets(&dir);
        assert_eq!(found.env_files, [".env", "app/.env.local"]);
        assert_eq!(found.sqlite_files, ["app/data.db"]);

        let env = env_file(&dir, ".env").unwrap();
        assert_eq!(
            (env.entries[0].key.as_str(), env.entries[0].length),
            ("SECRET", 7)
        );
        assert_eq!(env_value(&dir, ".env", "SECRET").unwrap().value, "hunter2");
        assert!(matches!(
            env_file(&dir, "../.env"),
            Err(InspectError::NotFound)
        ));
        assert!(matches!(
            env_file(&dir, "app/data.db"),
            Err(InspectError::Invalid(_))
        ));

        let tables = sqlite_tables(&dir, "app/data.db").await.unwrap();
        assert_eq!(tables[0].name, "people");
        let page = sqlite_rows(&dir, "app/data.db", "people", 0).await.unwrap();
        assert_eq!(page.columns, ["id", "name", "score", "pic"]);
        assert_eq!(
            page.rows[0],
            [
                Some("1".to_owned()),
                Some("Ada".to_owned()),
                Some("1.5".to_owned()),
                Some("<2 bytes>".to_owned())
            ]
        );
        assert_eq!(page.rows[1][1], None);
        assert!(!page.more);
        assert!(matches!(
            sqlite_rows(&dir, "app/data.db", "people; DROP TABLE people", 0).await,
            Err(InspectError::Invalid(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn psql_output_and_queries_are_built_safely() {
        assert_eq!(
            parse_csv("a,b\n\"x,1\",\"say \"\"hi\"\"\"\n\"two\nlines\",\n"),
            vec![
                vec!["a".to_owned(), "b".to_owned()],
                vec!["x,1".to_owned(), "say \"hi\"".to_owned()],
                vec!["two\nlines".to_owned(), String::new()],
            ]
        );
        assert_eq!(
            postgres_page_sql("public.my\"t", 50).unwrap(),
            "SELECT * FROM \"public\".\"my\"\"t\" LIMIT 51 OFFSET 50"
        );
        assert!(postgres_page_sql("nodot", 0).is_err());
        assert!(check_url("mysql://x").is_err());
        let args = psql_args(" postgres://u@h/db ", "SELECT 1");
        assert!(args.contains(&"postgres://u@h/db".to_owned()));
        assert!(args.contains(&"--csv".to_owned()));
    }

    #[test]
    fn docker_lines_become_containers() {
        let listed = parse_containers(
            "{\"ID\":\"abc\",\"Names\":\"web\",\"Image\":\"nginx\",\"Status\":\"Up 2 hours\",\"Ports\":\"80/tcp\"}\nnot json\n",
        );
        assert_eq!(listed.len(), 1);
        assert_eq!(
            (listed[0].name.as_str(), listed[0].status.as_str()),
            ("web", "Up 2 hours")
        );
    }
}
