# Inspecting a session's data (read-only)

The **Inspect** tab in a session's workspace panel shows what a project keeps
beside its code without changing any of it (PRD 2.0 §8.4, issue #512).

| Viewer | What it shows | How it stays read-only |
|---|---|---|
| `.env` files | Each variable's name and how long its value is. A value shows only after **Show**, one at a time. | The file is only read. |
| SQLite | Every `.db`, `.sqlite` or `.sqlite3` file, its tables and views, and 50 rows at a time. | The database opens in SQLite's read-only mode and is never created. |
| Postgres | The tables of the database at a connection URL you type, and 50 rows at a time. | Queries run through `psql` with `default_transaction_read_only=on`. The URL is not saved. |
| Containers | The running containers: name, image, status and ports. | Only `docker ps` runs. Docker is never started. |

Files are found up to three folders below the session's folder. Dependency and
build folders (`node_modules`, `target`, `dist`, `build`, `.venv`, `vendor` and
`.git`) are skipped. A path that leaves the folder is refused.

Postgres needs the `psql` command on the computer that runs the host. Without
it the viewer says so and nothing else changes.

Long values are cut at 500 characters, and a blob shows as its size.

## API

All routes are under `/api/sessions/{id}`.

| Route | Answer |
|---|---|
| `GET /inspect` | `InspectTargets`: the `.env` files and SQLite databases found |
| `GET /inspect/env?file=` | `EnvFile`: keys and value lengths |
| `GET /inspect/env/value?file=&key=` | `EnvValue`: one value |
| `GET /inspect/sqlite?file=` | `DbTable[]` |
| `GET /inspect/sqlite/rows?file=&table=&offset=` | `DbRows` |
| `POST /inspect/postgres` | `PostgresRequest` with no `table` gives `DbTable[]`; with one, `DbRows` |
| `GET /inspect/containers` | `ContainerStatus` |

Errors: `inspect_not_found` (404) for a file outside the folder or missing,
`psql_missing` (503) when `psql` isn't installed.
