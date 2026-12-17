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

## Restoring

Restore a backup from the folder or from any backup file on the host. The
passphrase is checked, then the backup is unpacked into
`restore-pending` in the data folder. Nothing in use changes until the
host starts again: before the database opens, the current data moves to
`restore-previous-<time>` in the data folder and the backup's takes its
place. A staged restore can be cancelled until then.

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
