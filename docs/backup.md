# Backups

Settings → Backup & Export makes encrypted backups of everything Ingenious
keeps, to a folder on the host, by hand or on a schedule, and restores one
(PRD 2.0 §15).

## What a backup holds

One file, `ingenious-backup-<UTC time>.ingbak`, holding a gzipped tar of:

| Entry | What |
| :--- | :--- |
| `manifest.json` | Archive format, when it was made, the app version |
| `db/ingenious.db` | A consistent copy of the database, made with `VACUUM INTO` while the host runs |
| `db/secret.key` | The key the secret store uses, so saved keys open after a restore |
| `db/sessions/` | Session logs |
| `data/` | The data folder: rules, plugins, hooks, skills and the rest |

Git worktrees, the backup folder itself, half-written `*.tmp` files and
earlier restore folders are left out.

## Encryption

The passphrase becomes an AES-256-GCM key with PBKDF2-HMAC-SHA256
(600,000 rounds, a random 16-byte salt). The archive is sealed in 1 MiB
chunks, each with its own nonce: a random 7-byte prefix, a 4-byte chunk
counter and a byte that marks the last chunk, so a file cut short or with
chunks reordered does not open. The header is
`INGENIOUS-BACKUP\x01`, the round count, the salt and the nonce prefix.

A wrong passphrase fails on the first chunk. Without the passphrase a
backup cannot be opened; Ingenious keeps no copy of it outside the host.

## Scheduled backups

Choose a folder, a schedule (off, daily or weekly), how many backups to
keep (1 to 100, default 7) and a passphrase. The passphrase is kept in the
host's secret store, never in a plain setting. The host looks every minute
whether a backup is due and keeps only the newest backups it named itself.
A failure shows on the page and is tried again after the next period.

## S3-compatible storage

Backups can also go to a bucket on AWS S3, Cloudflare R2, MinIO, Backblaze
B2 or another S3-compatible service. Give the endpoint (`https`, or `http`
only to this machine), bucket, region, an optional folder in the bucket,
and an access key and secret key. The keys are kept in the host's secret
store and never sent back to the page.

Requests are signed with AWS Signature Version 4, and every body's hash is
signed with it. A backup goes up in one request when it is small and as a
multipart upload of 16 MiB parts otherwise; a failed multipart upload is
aborted. The bucket keeps the same number of backups as the folder, and
only backups Ingenious named itself are ever deleted.

With no folder chosen, a backup is written to `backup-outbox` in the data
folder, uploaded, then removed. When an upload fails, the folder's copy
stays and the page shows the failure.

## Restoring

Restore a backup from the folder, from S3 storage (it is downloaded to
`backup-outbox` first and removed after) or from any backup file on the
host. The
passphrase is checked, then the backup is unpacked into
`restore-pending` in the data folder. Nothing in use changes until the
host starts again: before the database opens, the current data moves to
`restore-previous-<time>` in the data folder and the backup's takes its
place. A staged restore can be cancelled until then.

## Export

An export is a readable copy, not a backup: it cannot be restored. Settings
→ Backup & Export → Export now writes a zip to `exports/` in the app data
folder and keeps the last three. It holds:

- `chats/` and `projects/<name>/sessions/`: each chat or session as Markdown
  (what was said, tools and their results) and as its full event log in JSON.
- `projects.json`, and each project's `AGENTS.md` under `projects/<name>/`.
- `memory/rules.md` and `memory/preferences.md`.
- `schedules.json`, `settings.json`, `manifest.json` and a `README.md`.
- `secrets.json`: the names of stored secrets only.

Every value in the secret store, and the value of any setting whose name
says it holds a credential (token, password, key and the like), is replaced
with `[redacted]` wherever it appears in the export. Secrets shorter than six
characters are not searched for, so they cannot redact ordinary words.
Artifacts join the export once the artifact store exists.

## Endpoints

All are for this machine only; a paired device cannot reach them.

| Method | Path | |
| :--- | :--- | :--- |
| GET | `/api/settings/backup` | Settings, last backup, the folder's backups, a waiting restore |
| PUT | `/api/settings/backup/settings` | Folder, schedule, keep, passphrase (`null` keeps it, `""` removes it) |
| POST | `/api/settings/backup/run` | Back up now, with the given or saved passphrase |
| POST | `/api/settings/backup/inspect` | Check a passphrase and read a backup's manifest |
| POST | `/api/settings/backup/restore` | Stage a restore; needs `"confirm": true` |
| DELETE | `/api/settings/backup/restore` | Cancel a staged restore |
| PUT | `/api/settings/backup/s3` | S3 storage settings; keys `null` keep them, `""` removes them |
| POST | `/api/settings/backup/s3/test` | List the bucket with the saved settings |
| GET | `/api/settings/export` | The exports kept on this machine |
| POST | `/api/settings/export` | Write a new export |
| GET | `/api/settings/export/{name}` | Download an export |
| DELETE | `/api/settings/export/{name}` | Delete an export |

`POST /api/settings/backup/restore` takes `"remote": true` to restore a key
from S3 storage.
